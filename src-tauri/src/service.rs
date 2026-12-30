//! The background part: a Windows service that serves one window at a time over a named pipe.
use std::ffi::{c_void, OsString};
use std::sync::mpsc::RecvTimeoutError;
use std::time::Duration;

use tokio::net::windows::named_pipe::{NamedPipeServer, ServerOptions};
use windows::core::w;
use windows::Win32::Foundation::{LocalFree, HLOCAL};
use windows::Win32::Security::Authorization::{ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1};
use windows::Win32::Security::{PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES};
use windows_service::service::*;
use windows_service::service_control_handler::{self, ServiceControlHandlerResult};
use windows_service::service_manager::{ServiceManager, ServiceManagerAccess};
use windows_service::{define_windows_service, service_dispatcher};

use crate::rules::PIPE;
use crate::{net, session};

const NAME: &str = "Hairpin";
type Res<T = ()> = Result<T, Box<dyn std::error::Error>>;

define_windows_service!(entry, main);

pub fn run() -> Res {
    Ok(service_dispatcher::start(NAME, entry)?)
}

fn main(_: Vec<OsString>) {
    let _ = serve();
}

fn serve() -> Res {
    let (stop, stopped) = std::sync::mpsc::channel();
    let handle = service_control_handler::register(NAME, move |c| match c {
        ServiceControl::Stop | ServiceControl::Shutdown => {
            let _ = stop.send(());
            ServiceControlHandlerResult::NoError
        }
        ServiceControl::Interrogate => ServiceControlHandlerResult::NoError,
        _ => ServiceControlHandlerResult::NotImplemented,
    })?;
    let say = |state, accept, code| {
        handle.set_service_status(ServiceStatus {
            service_type: ServiceType::OWN_PROCESS,
            current_state: state,
            controls_accepted: accept,
            exit_code: ServiceExitCode::Win32(code),
            checkpoint: 0,
            wait_hint: Duration::from_secs(15),
            process_id: None,
        })
    };
    say(ServiceState::StartPending, ServiceControlAccept::empty(), 0)?;
    net::tidy();
    let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build()?;
    let pipe = { let _in = rt.enter(); open_pipe() };
    let job = pipe.map(|p| rt.spawn(listen(p)));
    say(ServiceState::Running, ServiceControlAccept::STOP | ServiceControlAccept::SHUTDOWN, 0)?;
    // Ends when Windows says so, or with an error if the pipe is lost, so that Windows starts it again.
    let code = loop {
        match stopped.recv_timeout(Duration::from_secs(1)) {
            Err(RecvTimeoutError::Timeout) if matches!(&job, Ok(j) if !j.is_finished()) => {}
            Err(_) => break 1,
            Ok(()) => break 0,
        }
    };
    let _ = say(ServiceState::StopPending, ServiceControlAccept::empty(), 0);
    rt.shutdown_timeout(Duration::from_secs(10));
    net::tidy();
    say(ServiceState::Stopped, ServiceControlAccept::empty(), code)?;
    Ok(())
}

/// Who may talk to the service: Windows itself, administrators, and whoever is signed in at this
/// PC. 0x12019b is read and write without the right to make another pipe with this name.
fn open_pipe() -> std::io::Result<NamedPipeServer> {
    let mut sd = PSECURITY_DESCRIPTOR::default();
    unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            w!("D:P(A;;GA;;;SY)(A;;GA;;;BA)(A;;0x12019b;;;IU)"), SDDL_REVISION_1, &mut sd, None,
        )?;
        let mut attributes = SECURITY_ATTRIBUTES {
            nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: sd.0,
            bInheritHandle: false.into(),
        };
        let pipe = ServerOptions::new()
            .first_pipe_instance(true)
            .reject_remote_clients(true)
            .max_instances(1)
            .create_with_security_attributes_raw(PIPE, (&mut attributes as *mut SECURITY_ATTRIBUTES).cast::<c_void>());
        LocalFree(Some(HLOCAL(sd.0)));
        pipe
    }
}

async fn listen(mut pipe: NamedPipeServer) {
    let host = session::Host { lookup: net::lookup, hold: net::hold, network: net::network };
    loop {
        if pipe.connect().await.is_ok() {
            session::run(&mut pipe, host).await;
        }
        if pipe.disconnect().is_err() { return }
    }
}

fn manager(access: ServiceManagerAccess) -> Res<ServiceManager> {
    Ok(ServiceManager::local_computer(None::<&str>, access)?)
}

pub fn install() -> Res {
    let info = ServiceInfo {
        name: NAME.into(),
        display_name: NAME.into(),
        service_type: ServiceType::OWN_PROCESS,
        start_type: ServiceStartType::AutoStart,
        error_control: ServiceErrorControl::Normal,
        executable_path: std::env::current_exe()?,
        launch_arguments: vec!["--service".into()],
        dependencies: vec![],
        account_name: None,
        account_password: None,
    };
    let m = manager(ServiceManagerAccess::CONNECT | ServiceManagerAccess::CREATE_SERVICE)?;
    let access = ServiceAccess::CHANGE_CONFIG | ServiceAccess::START | ServiceAccess::QUERY_STATUS;
    let s = match m.open_service(NAME, access) {
        Ok(s) => { s.change_config(&info)?; s }
        Err(_) => m.create_service(&info, access)?,
    };
    s.set_description("Lets you join your own game server from inside your home, while Hairpin is on.")?;
    s.update_failure_actions(ServiceFailureActions {
        reset_period: ServiceFailureResetPeriod::After(Duration::from_secs(3600)),
        reboot_msg: None,
        command: None,
        actions: Some(vec![ServiceAction { action_type: ServiceActionType::Restart, delay: Duration::from_secs(2) }; 3]),
    })?;
    s.set_failure_actions_on_non_crash_failures(true)?;
    if s.query_status()?.current_state == ServiceState::Stopped {
        s.start::<&str>(&[])?;
    }
    Ok(())
}

pub fn stop() -> Res {
    let s = manager(ServiceManagerAccess::CONNECT)?.open_service(NAME, ServiceAccess::STOP | ServiceAccess::QUERY_STATUS)?;
    let _ = s.stop();
    for _ in 0..200 {
        if s.query_status()?.current_state == ServiceState::Stopped { return Ok(()) }
        std::thread::sleep(Duration::from_millis(100));
    }
    Err("the service didn't stop".into())
}

pub fn uninstall() -> Res {
    let _ = stop();
    net::tidy();
    net::forget();
    manager(ServiceManagerAccess::CONNECT)?.open_service(NAME, ServiceAccess::DELETE)?.delete()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::{Phase, Status, Want};
    use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
    use tokio::net::windows::named_pipe::ClientOptions;

    /// As the person at this PC, without administrator rights. Stop an installed Hairpin first.
    #[tokio::test]
    async fn a_window_can_talk_come_back_and_not_share() {
        let job = tokio::spawn(listen(open_pipe().unwrap()));
        assert!(open_pipe().is_err(), "a second pipe with this name");
        for _ in 0..2 {
            let mut window = loop {
                match ClientOptions::new().open(PIPE) {
                    Ok(w) => break BufReader::new(w),
                    Err(_) => tokio::time::sleep(Duration::from_millis(20)).await,
                }
            };
            assert!(ClientOptions::new().open(PIPE).is_err(), "a second window");
            let mut line = serde_json::to_vec(&Want::default()).unwrap();
            line.push(b'\n');
            window.write_all(&line).await.unwrap();
            let mut said = String::new();
            tokio::time::timeout(Duration::from_secs(5), window.read_line(&mut said)).await.unwrap().unwrap();
            assert_eq!(serde_json::from_str::<Status>(&said).unwrap().phase, Phase::Off);
        }
        job.abort();
    }
}
