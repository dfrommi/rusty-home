use futures::future::select_all;
use std::future::Future;
use tokio::task::{JoinError, JoinHandle};

pub type AppTask = (&'static str, JoinHandle<()>);

pub fn spawn_app_task(name: &'static str, future: impl Future<Output = ()> + Send + 'static) -> AppTask {
    (name, tokio::spawn(future))
}

pub async fn supervise(mut tasks: Vec<AppTask>) -> ! {
    let handles = tasks.iter_mut().map(|(_, handle)| handle);
    let (result, index, _) = select_all(handles).await;
    let task_name = tasks[index].0;

    for (_, handle) in tasks {
        handle.abort();
    }
    handle_task_exit(task_name, result);
}

fn handle_task_exit(task_name: &'static str, task_result: Result<(), JoinError>) -> ! {
    tracing::error!(task_name, "Application task exited; shutting down remaining tasks");

    match task_result {
        Ok(()) => panic!("Application task {task_name} exited unexpectedly"),
        Err(err) if err.is_panic() => {
            tracing::error!(task_name, "Application task panicked");
            std::panic::resume_unwind(err.into_panic());
        }
        Err(err) => panic!("Application task {task_name} was cancelled unexpectedly: {err}"),
    }
}
