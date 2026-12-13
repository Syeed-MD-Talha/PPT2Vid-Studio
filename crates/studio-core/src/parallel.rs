//! Bounded work with one coordinator for durable writes and progress.
use anyhow::Result;
use std::{
    collections::VecDeque,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Mutex,
    },
};

pub(crate) fn run<T: Send, R: Send>(
    tasks: Vec<T>,
    workers: usize,
    cancel: &AtomicBool,
    work: impl Fn(T) -> Result<R> + Sync,
    completed: impl FnMut(R) -> Result<()>,
) -> Result<()> {
    run_workers(tasks, workers, cancel, |_, task| work(task), completed)
}

pub(crate) fn run_workers<T: Send, R: Send>(
    tasks: Vec<T>,
    workers: usize,
    cancel: &AtomicBool,
    work: impl Fn(usize, T) -> Result<R> + Sync,
    mut completed: impl FnMut(R) -> Result<()>,
) -> Result<()> {
    let workers = workers.max(1).min(tasks.len());
    if workers == 0 {
        return crate::service::check_cancel(cancel);
    }
    let queue = Mutex::new(VecDeque::from(tasks));
    let stop = AtomicBool::new(false);
    std::thread::scope(|scope| {
        let (send, receive) = mpsc::sync_channel(workers);
        for worker in 0..workers {
            let send = send.clone();
            let (queue, stop, work) = (&queue, &stop, &work);
            scope.spawn(move || {
                while !stop.load(Ordering::Relaxed) && !cancel.load(Ordering::Relaxed) {
                    let task = {
                        let mut queue = queue.lock().unwrap();
                        if stop.load(Ordering::Relaxed) || cancel.load(Ordering::Relaxed) {
                            break;
                        }
                        queue.pop_front()
                    };
                    let Some(task) = task else {
                        break;
                    };
                    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        work(worker, task)
                    }))
                    .unwrap_or_else(|_| {
                        Err(anyhow::anyhow!("Parallel worker stopped unexpectedly"))
                    });
                    if result.is_err() {
                        stop.store(true, Ordering::Relaxed);
                    }
                    if send.send(result).is_err() {
                        break;
                    }
                }
            });
        }
        drop(send);
        let mut error = None;
        let mut save_failed = false;
        for result in receive {
            let result = match result {
                Ok(value) if !save_failed => completed(value).inspect_err(|_| {
                    save_failed = true;
                }),
                Ok(_) => continue,
                Err(e) => Err(e),
            };
            if let Err(e) = result {
                stop.store(true, Ordering::Relaxed);
                if error.is_none() {
                    error = Some(e);
                }
            }
        }
        if let Some(error) = error {
            return Err(error);
        }
        crate::service::check_cancel(cancel)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{atomic::AtomicUsize, Barrier};
    #[test]
    fn work_overlaps_with_a_bounded_pool_and_one_writer() {
        let barrier = Barrier::new(2);
        let active = AtomicUsize::new(0);
        let peak = AtomicUsize::new(0);
        let mut saved = Vec::new();
        run(
            (0..6).collect(),
            2,
            &AtomicBool::new(false),
            |i| {
                let now = active.fetch_add(1, Ordering::SeqCst) + 1;
                peak.fetch_max(now, Ordering::SeqCst);
                barrier.wait();
                active.fetch_sub(1, Ordering::SeqCst);
                Ok(i)
            },
            |i| {
                saved.push(i);
                Ok(())
            },
        )
        .unwrap();
        saved.sort();
        assert_eq!(saved, (0..6).collect::<Vec<_>>());
        assert_eq!(peak.load(Ordering::SeqCst), 2);
    }
    #[test]
    fn in_flight_success_is_saved_after_another_worker_fails() {
        let barrier = Barrier::new(2);
        let mut saved = Vec::new();
        let result = run(
            vec![0, 1],
            2,
            &AtomicBool::new(false),
            |i| {
                barrier.wait();
                if i == 0 {
                    anyhow::bail!("provider failed");
                }
                Ok(i)
            },
            |i| {
                saved.push(i);
                Ok(())
            },
        );
        assert!(result.unwrap_err().to_string().contains("provider failed"));
        assert_eq!(saved, vec![1]);
    }
    #[test]
    fn already_cancelled_work_does_not_start() {
        assert!(run(
            vec![0],
            2,
            &AtomicBool::new(true),
            |_| -> Result<()> { panic!("cancelled work started") },
            |_| Ok(())
        )
        .is_err());
    }
}
