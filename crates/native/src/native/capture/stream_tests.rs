use super::*;
use crate::native::capture::shape::Area;

/// Resource-only probe: no Capture message, source, pixels, or input is created.
/// Run alone with --ignored --exact --nocapture to avoid unrelated test CPU.
#[test]
#[ignore = "manual resource comparison of an empty native worker, without capture"]
fn idle_worker_resource_probe_never_requests_native_capture() {
    fn usage() -> (f64, i64, i64) {
        let mut result = std::mem::MaybeUninit::<libc::rusage>::uninit();
        assert_eq!(
            // SAFETY: getrusage initializes this correctly sized output on success.
            unsafe { libc::getrusage(libc::RUSAGE_SELF, result.as_mut_ptr()) },
            0
        );
        // SAFETY: successful getrusage initialized every field above.
        let result = unsafe { result.assume_init() };
        let seconds = |time: libc::timeval| time.tv_sec as f64 + time.tv_usec as f64 / 1_000_000.0;
        (
            seconds(result.ru_utime) + seconds(result.ru_stime),
            result.ru_nvcsw,
            result.ru_nivcsw,
        )
    }
    fn sample(label: &str) {
        let start = Instant::now();
        let before = usage();
        std::thread::sleep(Duration::from_secs(2));
        let after = usage();
        eprintln!(
            "{label}: wall_ms={:.2} cpu_ms={:.3} voluntary_switches={} involuntary_switches={}",
            start.elapsed().as_secs_f64() * 1000.0,
            (after.0 - before.0) * 1000.0,
            after.1 - before.1,
            after.2 - before.2,
        );
    }
    sample("baseline");
    let slot = Arc::new(Slot::default());
    let worker_slot = slot.clone();
    let (send, receive) = mpsc::sync_channel(1);
    let worker = std::thread::spawn(move || run(receive, worker_slot));
    // Exclude launchctl manager lookup and CF run-loop initialization.
    std::thread::sleep(Duration::from_secs(1));
    sample("empty-native-worker");
    assert_eq!(slot.diagnostics.snapshot()["requests"], 0);
    assert_eq!(slot.diagnostics.snapshot()["setupStarts"], 0);
    assert_eq!(slot.diagnostics.snapshot()["callbacks"], 0);
    assert!(slot.pending.lock().unwrap().is_none());
    drop(send);
    worker.join().unwrap();
}

const FOREVER: Duration = Duration::from_secs(3600);

fn preparing(slot: &Slot, wait: Duration) -> u64 {
    let generation = slot.invalidate();
    let until = Instant::now() + wait;
    slot.advance(Event::Replace);
    assert!(
        slot.advance(Event::Prepare { generation, until })
            .prepares(generation)
    );
    generation
}

#[test]
fn native_objects_preparation_drain_and_any_pending_request_prevent_quiescence() {
    let slot = Slot::default();
    assert!(slot.quiescent());
    let generation = preparing(&slot, FOREVER);
    assert!(!slot.quiescent());
    slot.advance(Event::Opened { generation });
    assert!(!slot.quiescent());
    slot.advance(Event::Stop);
    assert!(!slot.quiescent());
    slot.advance(Event::StopConfirmed { generation });
    assert!(!slot.quiescent());
    slot.advance(Event::Drained);
    assert!(slot.quiescent());
    let (pending, _reply) = request(1);
    let alive = pending.alive.clone();
    slot.begin(pending);
    assert!(!slot.quiescent());
    alive.store(false, Ordering::Release);
    assert!(!slot.quiescent(), "pending cancellation must finish first");
    slot.cancel();
    assert!(slot.quiescent());
}

#[test]
fn a_capture_wakes_the_quiescent_receiver_and_preparation_restores_timed_polling() {
    let slot = Arc::new(Slot::default());
    let (send, incoming) = mpsc::sync_channel(1);
    let (started, ready) = mpsc::sync_channel(1);
    let (finished, outcome) = mpsc::sync_channel(1);
    let worker_slot = slot.clone();
    let worker = std::thread::spawn(move || {
        started.send(()).unwrap();
        let result = receive(&incoming, &worker_slot);
        finished.send(()).unwrap();
        let Message::Capture(pending) = result.unwrap() else {
            panic!("expected Capture")
        };
        let generation = preparing(&worker_slot, FOREVER);
        worker_slot.begin(pending);
        assert!(matches!(
            receive(&incoming, &worker_slot),
            Err(mpsc::RecvTimeoutError::Timeout)
        ));
        worker_slot.advance(Event::Opened { generation });
        // The source now owns a native stream even after its reply is sent.
        worker_slot.finish(1, Ok(shot(42)));
        assert!(matches!(
            receive(&incoming, &worker_slot),
            Err(mpsc::RecvTimeoutError::Timeout)
        ));
        worker_slot.advance(Event::EndedByMacos { generation });
        worker_slot.advance(Event::Drained);
        assert!(
            worker_slot.quiescent(),
            "confirmed drain permits quiescence"
        );
    });
    ready.recv().unwrap();
    assert!(
        matches!(
            outcome.recv_timeout(Duration::from_millis(20)),
            Err(mpsc::RecvTimeoutError::Timeout)
        ),
        "an empty owner must block beyond the 4 ms active poll"
    );
    let (pending, reply) = request(1);
    send.send(Message::Capture(pending)).unwrap();
    outcome.recv_timeout(Duration::from_secs(1)).unwrap();
    assert_eq!(reply.recv().unwrap().unwrap().rgb, vec![42; 24]);
    worker.join().unwrap();
}

#[test]
fn explicit_stop_and_sender_departure_wake_a_quiescent_receiver() {
    for stop in [true, false] {
        let slot = Arc::new(Slot::default());
        let worker_slot = slot.clone();
        let (send, incoming) = mpsc::sync_channel(1);
        let (started, ready) = mpsc::sync_channel(1);
        let (finished, outcome) = mpsc::sync_channel(1);
        let worker = std::thread::spawn(move || {
            started.send(()).unwrap();
            let result = receive(&incoming, &worker_slot);
            finished
                .send(matches!(result, Ok(Message::Stop(_))))
                .unwrap();
        });
        ready.recv().unwrap();
        assert!(matches!(
            outcome.recv_timeout(Duration::from_millis(20)),
            Err(mpsc::RecvTimeoutError::Timeout)
        ));
        if stop {
            slot.stop();
            let (ack, _reply) = mpsc::sync_channel(1);
            send.send(Message::Stop(ack)).unwrap();
        } else {
            drop(send);
        }
        assert_eq!(outcome.recv_timeout(Duration::from_secs(1)).unwrap(), stop);
        worker.join().unwrap();
    }
}

fn key() -> Key {
    Key {
        epoch: InputEpoch {
            uid: 502,
            security_session_id: 123,
            display_id: 9,
            width: 1600.0,
            height: 1000.0,
            process_id: 77,
        },
        width: 4,
        height: 2,
        scale: 2.0,
    }
}

/// The whole of the test stream's picture, at its own size.
fn whole() -> Shape {
    Shape::whole((4, 2), None)
}

fn request(id: u64) -> (Pending, Receiver<Result<RawShot>>) {
    let (reply, receive) = mpsc::sync_channel(1);
    (
        Pending {
            made: Instant::now(),
            shape: whole(),
            hushed: None,
            id,
            checkpoint: 500,
            key: key(),
            alive: Arc::new(AtomicBool::new(true)),
            reply,
        },
        receive,
    )
}

fn shot(value: u8) -> RawShot {
    RawShot {
        rgb: Buffer::copy_from(&[value; 24]).unwrap(),
        width: 4,
        height: 2,
        scale: 2.0,
    }
}

#[test]
fn only_complete_or_unchanged_samples_strictly_after_the_mach_checkpoint_answer() {
    let stamped = |status: SCFrameStatus, time| Metadata {
        status: status.0 as i64,
        time: Some(time),
    };
    assert_eq!(
        eligibility(stamped(SCFrameStatus::Complete, 501), 500, 1000),
        Eligibility::Frame
    );
    assert_eq!(
        eligibility(stamped(SCFrameStatus::Idle, 501), 500, 1000),
        Eligibility::Unchanged
    );
    for status in [SCFrameStatus::Complete, SCFrameStatus::Idle] {
        assert_eq!(
            eligibility(stamped(status, 500), 500, 1000),
            Eligibility::Old
        );
        assert_eq!(
            eligibility(stamped(status, 499), 500, 1000),
            Eligibility::Old
        );
        assert_eq!(
            eligibility(stamped(status, 1001), 500, 1000),
            Eligibility::Future
        );
        assert_eq!(
            eligibility(stamped(status, 1), 0, 1000),
            Eligibility::Incomplete
        );
        let unstamped = Metadata {
            status: status.0 as i64,
            time: None,
        };
        assert_eq!(eligibility(unstamped, 500, 1000), Eligibility::Incomplete);
    }
    for status in [
        SCFrameStatus::Blank,
        SCFrameStatus::Started,
        SCFrameStatus::Stopped,
        SCFrameStatus::Suspended,
    ] {
        assert_eq!(
            eligibility(stamped(status, 501), 500, 1000),
            Eligibility::OtherStatus
        );
    }
}

#[test]
fn a_sample_stamped_within_one_refresh_ahead_still_answers() {
    let now = checkpoint();
    let ahead = Metadata {
        status: SCFrameStatus::Idle.0 as i64,
        time: Some(now + ticks(Duration::from_millis(6))),
    };
    assert_eq!(
        eligibility(ahead, now - 1, latest()),
        Eligibility::Unchanged
    );
    let far = Metadata {
        status: SCFrameStatus::Complete.0 as i64,
        time: Some(now + ticks(Duration::from_secs(1))),
    };
    assert_eq!(eligibility(far, now - 1, latest()), Eligibility::Future);
}

#[test]
fn every_part_of_the_exact_native_epoch_remains_required() {
    let expected = key().epoch;
    assert!(validate_epoch(&expected, &expected).is_ok());
    for field in 0..6 {
        let mut changed = expected.clone();
        match field {
            0 => changed.uid += 1,
            1 => changed.security_session_id += 1,
            2 => changed.display_id += 1,
            3 => changed.width += 1.0,
            4 => changed.height += 1.0,
            _ => changed.process_id += 1,
        }
        assert_eq!(
            validate_epoch(&changed, &expected).unwrap_err().code,
            Code::SessionChanged
        );
    }
}

#[test]
fn replacing_one_pending_request_cancels_it_and_cannot_deliver_its_old_result() {
    let slot = Slot::default();
    let (first, first_reply) = request(1);
    let alive = first.alive.clone();
    slot.begin(first);
    let (second, second_reply) = request(2);
    slot.begin(second);
    assert!(!alive.load(Ordering::Acquire));
    assert_eq!(
        first_reply
            .recv()
            .unwrap()
            .err()
            .expect("cancelled old request")
            .code,
        Code::Cancelled
    );
    assert!(slot.settle(0, Ok(Some((1, shot(1))))));
    assert!(matches!(
        second_reply.try_recv(),
        Err(mpsc::TryRecvError::Empty)
    ));
    assert!(slot.settle(0, Ok(Some((2, shot(2))))));
    assert_eq!(second_reply.recv().unwrap().unwrap().rgb, vec![2; 24]);
    assert!(slot.pending.lock().unwrap().is_none());
}

#[test]
fn cancelling_during_a_pixel_copy_prevents_its_late_pixels_from_escaping() {
    let slot = Slot::default();
    let (pending, reply) = request(1);
    let alive = pending.alive.clone();
    slot.begin(pending);
    alive.store(false, Ordering::Release);
    assert!(slot.settle(0, Ok(Some((1, shot(42))))));
    assert!(matches!(
        reply.try_recv(),
        Err(mpsc::TryRecvError::Disconnected)
    ));
    assert!(slot.pending.lock().unwrap().is_none());
}

#[test]
fn guard_failure_invalidates_the_generation_and_retains_its_permission_error() {
    let slot = Slot::default();
    let (pending, reply) = request(1);
    slot.begin(pending);
    let generation = slot.generation.load(Ordering::Acquire);
    slot.fail(Error::new(Code::Permission, "consent revoked"));
    assert!(slot.stopping());
    assert!(slot.generation.load(Ordering::Acquire) > generation);
    assert_eq!(
        reply
            .recv()
            .unwrap()
            .err()
            .expect("permission refusal")
            .code,
        Code::Permission
    );
    assert_eq!(slot.failure().unwrap().code, Code::Permission);
    assert!(!fallback_allowed(&slot.failure().unwrap()));
}

#[test]
fn a_live_owner_survives_request_gaps_but_explicit_close_cancels_delivery() {
    let slot = Slot::default();
    let start = Instant::now();
    let mut watchdog = Watchdog(start);
    let (pending, reply) = request(1);
    let alive = pending.alive.clone();
    slot.begin(pending);
    let mut checks = 0;
    // Simulate a connected reader applying backpressure for several seconds.
    // Time passing must only trigger security checks, never cancel ownership.
    for milliseconds in [19, 20, 500, 1001, 2000, 9000] {
        watchdog.poll(start + Duration::from_millis(milliseconds), &slot, || {
            checks += 1;
            Ok(())
        });
        assert!(!slot.stopping());
        assert_eq!(slot.generation.load(Ordering::Acquire), 0);
        assert!(alive.load(Ordering::Acquire));
        assert!(matches!(reply.try_recv(), Err(mpsc::TryRecvError::Empty)));
    }
    assert_eq!(checks, 5);
    slot.stop();
    assert!(slot.stopping());
    assert_eq!(slot.generation.load(Ordering::Acquire), 1);
    assert!(!alive.load(Ordering::Acquire));
    assert_eq!(reply.recv().unwrap().err().unwrap().code, Code::Cancelled);
    // A callback finishing after close cannot give pixels new authority.
    assert!(slot.settle(1, Ok(Some((1, shot(42))))));
    assert!(slot.pending.lock().unwrap().is_none());
}

#[test]
fn security_watchdog_stops_an_idle_owner_and_preserves_the_original_refusal() {
    for code in [
        Code::OnConsole,
        Code::Identity,
        Code::SessionChanged,
        Code::Permission,
    ] {
        let slot = Slot::default();
        let start = Instant::now();
        let mut watchdog = Watchdog(start);
        let (pending, reply) = request(1);
        slot.begin(pending);
        watchdog.poll(start + Duration::from_secs(2), &slot, || {
            Err(Error::new(code, "synthetic refusal"))
        });
        assert!(slot.stopping());
        assert_eq!(slot.generation.load(Ordering::Acquire), 1);
        assert_eq!(reply.recv().unwrap().err().unwrap().code, code);
        assert_eq!(slot.failure().unwrap().code, code);
        assert_eq!(slot.diagnostics.snapshot()["guardErrors"], 1);
        // Stopping sources remain quarantined, without another guard/copy.
        watchdog.poll(start + Duration::from_secs(3), &slot, || {
            panic!("must await native stop and drain")
        });
    }
}

#[test]
fn unexpected_native_stop_is_counted_without_exposing_native_error_text() {
    let slot = Arc::new(Slot::default());
    let (pending, reply) = request(1);
    slot.begin(pending);
    let callback = Callback::new(key(), slot.clone(), 0);
    callback.stopped(|| Ok(()));
    assert!(slot.stopping());
    assert_eq!(reply.recv().unwrap().err().unwrap().code, Code::Capture);
    let stats = slot.diagnostics.snapshot();
    assert_eq!(stats["delegateStopErrors"], 1);
    assert_eq!(stats["nativeReason"], "stop-error");
    callback.stopped(|| panic!("duplicate callback cannot query another proof"));
    assert_eq!(slot.diagnostics.snapshot()["delegateStopErrors"], 1);
}

#[test]
fn native_stop_after_explicit_close_is_not_reported_as_a_source_failure() {
    let slot = Arc::new(Slot::default());
    let callback = Callback::new(key(), slot.clone(), 0);
    slot.stop();
    callback.stopped(|| panic!("obsolete generation must not query native facts"));
    assert!(slot.failure().is_none());
    assert_eq!(slot.diagnostics.snapshot()["delegateStopErrors"], 0);
}

#[test]
fn preparing_or_stopping_a_source_prevents_reuse_until_native_drain_completes() {
    let slot = Arc::new(Slot::default());
    let generation = preparing(&slot, FOREVER);
    assert!(
        stop_native(&slot, Event::Stop, Duration::ZERO).is_err(),
        "an outstanding native setup remains quarantined"
    );
    assert!(slot.stopping());
    slot.advance(Event::Unopened { generation });
    stop_native(&slot, Event::Stop, Duration::ZERO)
        .expect("no native objects remain after setup cancellation");
    assert!(slot.quiescent());
}

#[test]
fn only_capture_availability_errors_can_fall_back_to_the_guarded_source() {
    assert!(fallback_allowed(&capture_error("idle timeout")));
    for code in [
        Code::Identity,
        Code::OnConsole,
        Code::SessionChanged,
        Code::Permission,
        Code::Cancelled,
        Code::Stopped,
        Code::Busy,
    ] {
        assert!(!fallback_allowed(&Error::new(code, "refused")));
    }
}

#[test]
fn failed_or_missing_stop_acknowledgements_never_confirm_a_native_source_is_stopped() {
    let slot = Arc::new(Slot::default());
    let generation = preparing(&slot, FOREVER);
    slot.advance(Event::Opened { generation });
    let stop = || stop_native(&slot, Event::Stop, Duration::ZERO);
    assert!(stop().is_err(), "macOS has not answered");
    slot.advance(Event::StopFailed { generation });
    assert!(stop().is_err(), "a failed source remains quarantined");
    assert_eq!(slot.phase(), Phase::Quarantined { generation });
    assert!(!replace_allowed(&slot));
    assert!(slot.stopping());
}

#[test]
fn a_recording_that_failed_to_stop_is_asked_again_by_the_next_stop() {
    let slot = Arc::new(Slot::default());
    let generation = preparing(&slot, FOREVER);
    slot.advance(Event::Opened { generation });
    slot.stop();
    slot.advance(Event::StopFailed { generation });

    let (messages, incoming) = mpsc::sync_channel(2);
    let shared = slot.clone();
    let worker = std::thread::spawn(move || run(incoming, shared));
    let asked = slot.clone();
    let macos = std::thread::spawn(move || {
        let deadline = Instant::now() + Duration::from_secs(10);
        while matches!(asked.phase(), Phase::Quarantined { .. }) && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(1));
        }
        asked.advance(Event::StopConfirmed { generation })
    });
    let (send, receive) = mpsc::sync_channel(1);
    messages.send(Message::Stop(send)).unwrap();
    receive
        .recv_timeout(Duration::from_secs(20))
        .unwrap()
        .expect("macOS confirmed the second ask");
    assert_eq!(macos.join().unwrap(), Phase::Ended { reopen: false });
    assert_eq!(slot.phase(), Phase::Idle);
    drop(messages);
    worker.join().unwrap();
}

#[test]
fn a_stop_macos_never_answers_is_given_up_and_asked_again_but_opens_nothing() {
    let slot = Arc::new(Slot::default());
    let generation = preparing(&slot, FOREVER);
    slot.advance(Event::Opened { generation });
    let stop = |why| stop_native(&slot, why, Duration::ZERO);
    for asked in 1..=2 {
        assert!(stop(Event::StopAgain).is_err());
        slot.expire(Instant::now());
        assert!(matches!(slot.phase(), Phase::Stopping { .. }));
        slot.expire(Instant::now() + STOP_ANSWER);
        assert_eq!(slot.phase(), Phase::Quarantined { generation });
        assert_eq!(slot.diagnostics.snapshot()["stopErrors"], asked);
        assert!(!replace_allowed(&slot));
    }
    slot.advance(Event::StopConfirmed { generation });
    stop(Event::Stop).expect("a late answer still counts");
    assert!(slot.quiescent());
}

#[test]
fn only_a_recording_that_had_started_is_taken_as_stopped_when_macos_knows_none() {
    let gone = Some(SCStreamErrorCode::AttemptToStopStreamState);
    for (refused, started, stopped) in [
        (None, true, true),
        (None, false, true),
        (gone, true, true),
        (gone, false, false),
        (Some(SCStreamErrorCode::InternalError), true, false),
    ] {
        assert_eq!(
            confirms_stop(refused, started),
            stopped,
            "{refused:?} {started}"
        );
    }
}

fn replace_allowed(slot: &Arc<Slot>) -> bool {
    stop_native(slot, Event::Replace, Duration::ZERO).is_ok()
}

#[test]
fn only_an_explicit_successful_stop_acknowledgement_allows_callback_drain() {
    let slot = Arc::new(Slot::default());
    let generation = preparing(&slot, FOREVER);
    slot.advance(Event::Opened { generation });
    assert!(!replace_allowed(&slot));
    slot.advance(Event::StopConfirmed { generation });
    assert!(replace_allowed(&slot));
}

#[test]
fn a_stream_macos_already_stopped_is_settled_by_its_own_stop_report() {
    use super::super::source::Source;
    use backstage_core::protocol::CaptureBackend;
    use std::cell::RefCell;

    thread_local! { static SLOT: RefCell<Arc<Slot>> = RefCell::default(); }
    fn stop() -> Result<()> {
        SLOT.with_borrow(|slot| stop_native(slot, Event::Stop, Duration::ZERO))
    }

    for reported in [false, true] {
        for stop_failed_first in [false, true] {
            let slot = Arc::new(Slot::default());
            SLOT.set(slot.clone());
            let source = Source::new(stop);
            let owner = source.admit(CaptureBackend::ScreenCaptureKit).unwrap();
            let generation = preparing(&slot, FOREVER);
            slot.advance(Event::Opened { generation });
            let stream = Callback::new(key(), slot.clone(), generation);
            if stop_failed_first {
                slot.stop();
                slot.advance(Event::StopFailed { generation });
            }
            if reported {
                stream.stopped(|| {
                    assert!(!slot.stopping(), "the worker waits for the whole report");
                    Ok(())
                });
            }
            slot.advance(Event::Stop);
            slot.advance(Event::StopFailed { generation });

            let _ = source.stop(owner, None);
            let later: Vec<_> = (0..3).map(|_| source.one_shot(|| ())).collect();
            assert!(
                later.iter().all(|later| later.is_ok() == reported),
                "macOS said the stream ended: {reported}; captures after it: {later:?}"
            );
        }
    }
}

#[test]
fn a_recording_macos_could_not_start_fails_its_request_and_leaves_nothing_to_stop() {
    for opened_first in [false, true] {
        for closed_first in [false, true] {
            let slot = Arc::new(Slot::default());
            let generation = preparing(&slot, FOREVER);
            let stream = Callback::new(key(), slot.clone(), generation);
            if opened_first {
                slot.advance(Event::Opened { generation });
            }
            let (pending, reply) = request(1);
            slot.begin(pending);
            if closed_first {
                slot.stop();
            }

            stream.start_answered(false, || Ok(()));

            let expected = if closed_first {
                Code::Cancelled
            } else {
                Code::Capture
            };
            assert_eq!(reply.recv().unwrap().err().unwrap().code, expected);
            assert_eq!(
                slot.diagnostics.snapshot()["setupErrors"],
                u64::from(!closed_first)
            );
            assert!(!stream.started.load(Ordering::Acquire));
            slot.advance(Event::Opened { generation });
            stop_native(&slot, Event::Stop, Duration::ZERO)
                .expect("a recording that never started needs no stop");
            assert!(slot.quiescent());
        }
    }
}

#[test]
fn a_recording_macos_started_still_has_to_be_stopped() {
    let slot = Arc::new(Slot::default());
    let generation = preparing(&slot, FOREVER);
    let stream = Callback::new(key(), slot.clone(), generation);
    slot.advance(Event::Opened { generation });
    stream.start_answered(true, || panic!("a start needs no further proof"));
    assert!(stream.started.load(Ordering::Acquire));
    assert_eq!(slot.diagnostics.snapshot()["setupSuccesses"], 1);
    assert!(stop_native(&slot, Event::Stop, Duration::ZERO).is_err());
}

#[test]
fn a_preparation_that_never_answers_is_given_up_and_its_late_answer_changes_nothing() {
    let slot = Arc::new(Slot::default());
    let late = preparing(&slot, Duration::ZERO);
    let (messages, incoming) = mpsc::sync_channel(2);
    let shared = slot.clone();
    let worker = std::thread::spawn(move || run(incoming, shared));
    let given_up = Instant::now() + Duration::from_secs(10);
    while !slot.quiescent() && Instant::now() < given_up {
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(slot.quiescent(), "{:?}", slot.phase());
    assert_eq!(slot.diagnostics.snapshot()["setupErrors"], 1);
    slot.stop();
    let (send, receive) = mpsc::sync_channel(1);
    messages.send(Message::Stop(send)).unwrap();
    receive
        .recv_timeout(Duration::from_secs(2))
        .unwrap()
        .expect("nothing is left to stop");
    drop(messages);
    worker.join().unwrap();

    slot.advance(Event::Unopened { generation: late });
    assert_eq!(slot.phase(), Phase::Idle);
    let newer = preparing(&slot, FOREVER);
    slot.advance(Event::Unopened { generation: late });
    assert!(!slot.phase().prepares(late));
    assert!(slot.phase().prepares(newer));
}

#[test]
fn a_stop_during_a_replacement_keeps_the_new_stream_from_opening() {
    let slot = Arc::new(Slot::default());
    assert!(replace_allowed(&slot));
    slot.stop();
    let generation = slot.invalidate();
    let until = Instant::now() + FOREVER;
    assert!(
        !slot
            .advance(Event::Prepare { generation, until })
            .prepares(generation)
    );
    assert!(slot.stopping());
}

/// A CoreVideo allocation containing synthetic colors, never a screen image.
fn sample() -> CFRetained<CMSampleBuffer> {
    use objc2_core_media::{
        CMSampleTimingInfo, CMVideoFormatDescription, CMVideoFormatDescriptionCreateForImageBuffer,
        kCMTimeInvalid,
    };
    use objc2_core_video::CVPixelBufferCreate;
    use std::ptr::NonNull;
    let mut raw_buffer = std::ptr::null_mut();
    // SAFETY: valid output pointer, opaque BGRA dimensions and no attributes.
    assert_eq!(
        // SAFETY: valid output pointer, BGRA dimensions, no attributes.
        unsafe {
            CVPixelBufferCreate(
                None,
                4,
                2,
                kCVPixelFormatType_32BGRA,
                None,
                NonNull::from(&mut raw_buffer),
            )
        },
        0
    );
    // SAFETY: a successful Create returned one owned CoreVideo reference.
    let buffer = unsafe { CFRetained::from_raw(NonNull::new(raw_buffer).unwrap()) };
    // SAFETY: exclusive access to the new synthetic buffer, with matching flags.
    assert_eq!(
        // SAFETY: exclusive new buffer; the matching unlock is below.
        unsafe { CVPixelBufferLockBaseAddress(&buffer, CVPixelBufferLockFlags::empty()) },
        0
    );
    let stride = CVPixelBufferGetBytesPerRow(&buffer);
    let length = CVPixelBufferGetDataSize(&buffer);
    assert!(length >= stride * 2);
    // SAFETY: the buffer is exclusively owned and locked; its allocation size
    // is reported by CoreVideo. Every byte is initialized before unlocking.
    let bytes = unsafe {
        std::slice::from_raw_parts_mut(CVPixelBufferGetBaseAddress(&buffer).cast::<u8>(), length)
    };
    bytes.fill(99);
    for y in 0..2 {
        for x in 0..4 {
            let offset = y * stride + x * 4;
            bytes[offset..offset + 4].copy_from_slice(if y == 0 {
                &[0, 0, 255, 255]
            } else {
                &[255, 0, 0, 255]
            });
        }
    }
    // SAFETY: matched with the successful write lock; no mutable borrow remains.
    assert_eq!(
        // SAFETY: matches the write lock and ends all exclusive byte access.
        unsafe { CVPixelBufferUnlockBaseAddress(&buffer, CVPixelBufferLockFlags::empty()) },
        0
    );
    let mut raw_description: *const CMVideoFormatDescription = std::ptr::null();
    // SAFETY: a live pixel buffer and a valid output for its owned description.
    assert_eq!(
        // SAFETY: live image and valid owned format-description output.
        unsafe {
            CMVideoFormatDescriptionCreateForImageBuffer(
                None,
                &buffer,
                NonNull::from(&mut raw_description),
            )
        },
        0
    );
    // SAFETY: successful Create returned an owned format-description reference.
    let description =
        unsafe { CFRetained::from_raw(NonNull::new(raw_description.cast_mut()).unwrap()) };
    // SAFETY: fixed numeric timing and CoreMedia's documented invalid decode
    // timestamp for uncompressed frames already in presentation order.
    let mut timing = unsafe {
        CMSampleTimingInfo {
            duration: CMTime::new(1, 60),
            presentationTimeStamp: CMTime::new(1, 60),
            decodeTimeStamp: kCMTimeInvalid,
        }
    };
    let mut raw_sample = std::ptr::null_mut();
    // SAFETY: live image/description and valid timing/output pointers; the
    // sample retains its buffer independently before these locals are dropped.
    assert_eq!(
        // SAFETY: live image/description and valid timing/sample outputs.
        unsafe {
            CMSampleBuffer::create_ready_with_image_buffer(
                None,
                &buffer,
                &description,
                NonNull::from(&mut timing),
                NonNull::from(&mut raw_sample),
            )
        },
        0
    );
    // SAFETY: successful Create returned the sample's one owned reference.
    unsafe { CFRetained::from_raw(NonNull::new(raw_sample).unwrap()) }
}

#[test]
fn locked_corevideo_pixels_keep_exact_synthetic_colors_and_orientation() {
    let sample = sample();
    // SAFETY: the synthetic sample holds its retained image buffer.
    let buffer = unsafe { sample.image_buffer() }.unwrap();
    let rgb = pixels(&buffer, 4, 2, whole()).unwrap();
    let mut expected = [255, 0, 0].repeat(4);
    expected.extend([0, 0, 255].repeat(4));
    assert_eq!(rgb, expected);
    assert!(
        pixels(&buffer, 3, 2, Shape::whole((3, 2), None)).is_err(),
        "dimension changes cannot reinterpret pixel storage"
    );
    // Re-reading proves the read-only lock was released symmetrically.
    assert_eq!(pixels(&buffer, 4, 2, whole()).unwrap(), expected);
}

#[test]
fn missing_or_incomplete_sample_metadata_never_becomes_a_new_frame() {
    let sample = sample();
    assert_eq!(metadata(&sample).unwrap(), None);
    // SAFETY: CoreMedia returns mutable CF dictionaries when requested; their
    // elements are checked/cast to the documented property-list types below.
    let attachments = unsafe { sample.sample_attachments_array(true) }.unwrap();
    // SAFETY: sample attachments are CF objects, with mutable dictionaries.
    let attachments = unsafe { CFRetained::cast_unchecked::<CFArray<CFType>>(attachments) };
    let dictionary = attachments
        .get(0)
        .unwrap()
        .downcast::<CFDictionary>()
        .unwrap();
    // SAFETY: CoreMedia documents each sample attachment dictionary as mutable.
    let dictionary = unsafe {
        CFRetained::cast_unchecked::<objc2_core_foundation::CFMutableDictionary<CFString, CFType>>(
            dictionary,
        )
    };
    // SAFETY: SDK-exported constant is a live immutable NSString.
    let status = unsafe { SCStreamFrameInfoStatus }.to_string();
    dictionary.set(&CFString::from_str(&status), CFNumber::new_i64(0).as_ref());
    assert_eq!(
        eligibility(metadata(&sample).unwrap().unwrap(), 500, 1000),
        Eligibility::Incomplete,
        "a complete status without displayTime is still unusable"
    );
    // SAFETY: SDK-exported constant is a live immutable NSString.
    let time = unsafe { SCStreamFrameInfoDisplayTime }.to_string();
    dictionary.set(&CFString::from_str(&time), CFNumber::new_i64(501).as_ref());
    assert_eq!(
        metadata(&sample).unwrap(),
        Some(Metadata {
            status: 0,
            time: Some(501)
        })
    );
}

#[test]
fn native_diagnostics_are_bounded_metadata_without_error_text_or_pixel_contents() {
    let diagnostics = Diagnostics::default();
    diagnostics.requests.store(4, Ordering::Relaxed);
    diagnostics.native_frames.store(1, Ordering::Relaxed);
    diagnostics.fallbacks.store(3, Ordering::Relaxed);
    *diagnostics.last_fallback.lock().unwrap() = Some("native-error");
    diagnostics.error(
        "start-error",
        &capture_error("private window or file information")
            .with("nativeReason", "no-exact-display".into()),
    );
    let snapshot = diagnostics.snapshot();
    assert_eq!(snapshot["nativeFrames"], 1);
    assert_eq!(snapshot["fallbacks"], 3);
    assert_eq!(snapshot["nativeReason"], "no-exact-display");
    assert_eq!(snapshot["lastFallback"], "native-error");
    let encoded = serde_json::to_string(&snapshot).unwrap();
    assert!(!encoded.contains("private window"));
    assert!(
        encoded.len() < 1024,
        "stats must leave room in the bounded protocol header"
    );
}

/// A synthetic sample whose metadata says `status`, displayed at `time`
/// when it has one.
fn marked(status: SCFrameStatus, time: Option<u64>) -> CFRetained<CMSampleBuffer> {
    let sample = sample();
    // SAFETY: this synthetic sample's mutable attachment array owns CF values.
    let attachments = unsafe { sample.sample_attachments_array(true) }.unwrap();
    // SAFETY: CoreMedia documents CF dictionaries in this attachment array.
    let attachments = unsafe { CFRetained::cast_unchecked::<CFArray<CFType>>(attachments) };
    let dictionary = attachments
        .get(0)
        .unwrap()
        .downcast::<CFDictionary>()
        .unwrap();
    // SAFETY: CoreMedia's sample-attachment dictionaries are mutable CF objects.
    let dictionary = unsafe {
        CFRetained::cast_unchecked::<objc2_core_foundation::CFMutableDictionary<CFString, CFType>>(
            dictionary,
        )
    };
    // SAFETY: the exported metadata keys are live immutable strings.
    let (status_key, time_key) = unsafe { (SCStreamFrameInfoStatus, SCStreamFrameInfoDisplayTime) };
    dictionary.set(
        &CFString::from_str(&status_key.to_string()),
        CFNumber::new_i64(status.0 as i64).as_ref(),
    );
    if let Some(time) = time {
        dictionary.set(
            &CFString::from_str(&time_key.to_string()),
            CFNumber::new_i64(time as i64).as_ref(),
        );
    }
    sample
}

fn stamped(status: SCFrameStatus, time: u64) -> CFRetained<CMSampleBuffer> {
    marked(status, Some(time))
}

/// A stream's callback whose session, display and consent checks pass,
/// and the mach time just after it started.
fn streaming(slot: &Arc<Slot>, generation: u64) -> (Callback, u64) {
    let callback = Callback {
        guard: |_| Ok(()),
        ..Callback::new(key(), slot.clone(), generation)
    };
    (callback, checkpoint())
}

/// A request made at mach time `checkpoint`, pending on `slot`.
fn asked(slot: &Slot, id: u64, checkpoint: u64) -> Receiver<Result<RawShot>> {
    let (mut pending, reply) = request(id);
    pending.checkpoint = checkpoint;
    slot.begin(pending);
    reply
}

/// Make `callback` look as if it last heard of its stream `ago`.
fn heard_long_ago(callback: &Callback, ago: Duration) {
    let then = checkpoint() - ticks(ago) - ticks(Duration::from_millis(1));
    callback.heard.store(then, Ordering::Release);
}

/// Make `callback` look as if its last valid sample was stamped `ago`.
fn proven_long_ago(callback: &Callback, ago: Duration) {
    let then = checkpoint() - ticks(ago) - ticks(Duration::from_millis(1));
    callback.stamped.store(then, Ordering::Release);
}

fn unanswered(reply: &Receiver<Result<RawShot>>) -> bool {
    matches!(reply.try_recv(), Err(mpsc::TryRecvError::Empty))
}

fn picture() -> Vec<u8> {
    let mut expected = [255, 0, 0].repeat(4);
    expected.extend([0, 0, 255].repeat(4));
    expected
}

#[test]
fn an_unchanged_sample_after_the_request_serves_the_newest_picture_again() {
    let slot = Arc::new(Slot::default());
    let (callback, t) = streaming(&slot, 0);
    callback.sample(&stamped(SCFrameStatus::Complete, t + 1));
    let reply = asked(&slot, 1, t + 2);
    callback.sample(&stamped(SCFrameStatus::Idle, t + 3));
    assert_eq!(reply.recv().unwrap().unwrap().rgb, picture());
    assert_eq!(slot.diagnostics.snapshot()["reusedFrames"], 1);
    assert!(slot.failure().is_none());
}

#[test]
fn an_unchanged_sample_from_before_the_request_never_answers_it() {
    let slot = Arc::new(Slot::default());
    let (callback, t) = streaming(&slot, 0);
    callback.sample(&stamped(SCFrameStatus::Complete, t + 1));
    let reply = asked(&slot, 1, t + 5);
    callback.sample(&stamped(SCFrameStatus::Idle, t + 5));
    assert!(unanswered(&reply));
    assert_eq!(slot.diagnostics.snapshot()["oldSamples"], 1);
}

#[test]
fn a_request_waits_for_the_streams_first_picture() {
    let slot = Arc::new(Slot::default());
    let (callback, t) = streaming(&slot, 0);
    let reply = asked(&slot, 1, t + 1);
    callback.sample(&stamped(SCFrameStatus::Idle, t + 2));
    heard_long_ago(&callback, SILENCE);
    callback.silent(1);
    assert!(
        unanswered(&reply),
        "no picture yet, so nothing to serve again"
    );
    callback.sample(&stamped(SCFrameStatus::Complete, t + 3));
    assert_eq!(reply.recv().unwrap().unwrap().rgb, picture());
    assert_eq!(slot.diagnostics.snapshot()["reusedFrames"], 0);
}

#[test]
fn a_new_stream_never_serves_the_previous_streams_picture() {
    let slot = Arc::new(Slot::default());
    let (previous, t) = streaming(&slot, 0);
    previous.sample(&stamped(SCFrameStatus::Complete, t + 1));
    // The stream is replaced, as on a stop, a renewal or a changed request.
    slot.generation.fetch_add(1, Ordering::AcqRel);
    let (next, u) = streaming(&slot, 1);
    let reply = asked(&slot, 1, u + 1);
    previous.sample(&stamped(SCFrameStatus::Idle, u + 2));
    heard_long_ago(&previous, SILENCE);
    previous.silent(1);
    next.sample(&stamped(SCFrameStatus::Idle, u + 2));
    heard_long_ago(&next, SILENCE);
    next.silent(1);
    assert!(unanswered(&reply));
    assert_eq!(slot.diagnostics.snapshot()["reusedFrames"], 0);
}

#[test]
fn a_blank_unreadable_or_badly_stamped_sample_leaves_no_picture_to_serve_again() {
    let far = ticks(Duration::from_secs(1));
    let gone: [fn(u64, u64) -> CFRetained<CMSampleBuffer>; 8] = [
        |t, _| stamped(SCFrameStatus::Blank, t + 2),
        |t, _| stamped(SCFrameStatus::Suspended, t + 2),
        |t, _| stamped(SCFrameStatus::Stopped, t + 2),
        |_, _| sample(),
        |_, _| marked(SCFrameStatus::Complete, None),
        |_, _| marked(SCFrameStatus::Idle, None),
        |t, far| stamped(SCFrameStatus::Complete, t + far),
        |t, _| stamped(SCFrameStatus::Complete, t),
    ];
    for gone in gone {
        let slot = Arc::new(Slot::default());
        let (callback, t) = streaming(&slot, 0);
        callback.sample(&stamped(SCFrameStatus::Complete, t + 1));
        callback.sample(&gone(t, far));
        let reply = asked(&slot, 1, t + 3);
        callback.sample(&stamped(SCFrameStatus::Idle, t + 4));
        heard_long_ago(&callback, SILENCE);
        callback.silent(1);
        assert!(unanswered(&reply));
    }
}

#[test]
fn a_changed_session_refuses_the_kept_picture_and_ends_the_stream() {
    let slot = Arc::new(Slot::default());
    let callback = Callback {
        guard: |_| Err(Error::new(Code::SessionChanged, "the display changed")),
        ..Callback::new(key(), slot.clone(), 0)
    };
    let t = checkpoint();
    callback.sample(&stamped(SCFrameStatus::Complete, t + 1));
    let reply = asked(&slot, 1, t + 2);
    callback.sample(&stamped(SCFrameStatus::Idle, t + 3));
    let refusal = reply.recv().unwrap().err().expect("no pixels");
    assert_eq!(refusal.code, Code::SessionChanged);
    assert!(!fallback_allowed(&refusal));
    assert!(slot.stopping());
    assert!(!callback.active.load(Ordering::Acquire));
    assert_eq!(slot.diagnostics.snapshot()["reusedFrames"], 0);
}

#[test]
fn a_silent_stream_serves_its_newest_picture_only_after_real_quiet_and_to_the_request_waiting() {
    let slot = Arc::new(Slot::default());
    let (callback, t) = streaming(&slot, 0);
    callback.sample(&stamped(SCFrameStatus::Complete, t + 1));
    let reply = asked(&slot, 1, t + 2);
    callback.silent(1);
    assert!(unanswered(&reply), "a sample was just delivered");
    heard_long_ago(&callback, SILENCE);
    callback.silent(2);
    assert!(
        unanswered(&reply),
        "an answered or replaced request stays so"
    );
    callback.silent(1);
    assert_eq!(reply.recv().unwrap().unwrap().rgb, picture());
    assert_eq!(slot.diagnostics.snapshot()["reusedFrames"], 1);
}

#[test]
fn samples_that_prove_nothing_keep_a_stream_from_counting_as_silent_but_not_from_renewal() {
    let slot = Arc::new(Slot::default());
    let (callback, t) = streaming(&slot, 0);
    callback.sample(&stamped(SCFrameStatus::Complete, t + 1));
    assert!(!callback.due());
    proven_long_ago(&callback, RENEW);
    let long_ago = callback.stamped.load(Ordering::Acquire);
    let reply = asked(&slot, 1, t + 2);
    // Delivered, but stamped before the last valid sample: no progress.
    callback.sample(&stamped(SCFrameStatus::Idle, long_ago - 1));
    assert!(!callback.quiet(SILENCE));
    assert!(callback.due(), "only a valid sample proves the stream");
    heard_long_ago(&callback, SILENCE);
    callback.silent(1);
    assert!(
        unanswered(&reply),
        "a stream due for renewal serves nothing"
    );
}

#[test]
fn a_still_screens_silent_stream_serves_its_newest_picture_past_the_short_renewal() {
    let slot = Arc::new(Slot::default());
    let (callback, t) = streaming(&slot, 0);
    callback.sample(&stamped(SCFrameStatus::Complete, t + 1));
    // macOS then sends nothing while the screen stays still.
    proven_long_ago(&callback, RENEW);
    heard_long_ago(&callback, RENEW);
    let reply = asked(&slot, 1, t + 2);
    callback.silent(1);
    let shot = reply.try_recv().expect("answered at once");
    assert_eq!(shot.unwrap().rgb, picture());
    assert_eq!(slot.diagnostics.snapshot()["reusedFrames"], 1);
}

#[test]
fn a_silent_stream_is_renewed_once_its_picture_is_too_old_to_trust() {
    let slot = Arc::new(Slot::default());
    let (callback, t) = streaming(&slot, 0);
    callback.sample(&stamped(SCFrameStatus::Complete, t + 1));
    proven_long_ago(&callback, RENEW);
    assert!(!callback.due(), "a still screen sends nothing for a while");
    proven_long_ago(&callback, SILENT_RENEW);
    heard_long_ago(&callback, SILENT_RENEW);
    assert!(callback.due());
    let reply = asked(&slot, 1, t + 2);
    callback.silent(1);
    assert!(
        unanswered(&reply),
        "a stream due for renewal serves nothing"
    );
}

#[test]
fn a_stream_still_without_its_first_picture_is_renewed_after_the_short_wait() {
    let slot = Arc::new(Slot::default());
    let (callback, _) = streaming(&slot, 0);
    assert!(!callback.due());
    proven_long_ago(&callback, RENEW);
    assert!(callback.due());
}

#[test]
fn silence_is_asked_only_after_its_wait_and_then_again_at_each_check() {
    let slot = Slot::default();
    let (pending, _reply) = request(1);
    slot.begin(pending);
    assert_eq!(
        slot.overdue(),
        None,
        "a new request still waits for a sample"
    );
    let (mut pending, _reply) = request(2);
    pending.made = Instant::now() - SILENCE;
    slot.begin(pending);
    assert_eq!(slot.overdue(), Some(2));
    assert_eq!(slot.overdue(), None);
    if let Some(request) = slot.pending.lock().unwrap().as_mut() {
        request.hushed = Some(Instant::now() - SILENCE_CHECK);
    }
    assert_eq!(slot.overdue(), Some(2));
}

#[test]
fn every_core_graphics_fallback_is_counted_with_its_reason() {
    let diagnostics = Diagnostics::default();
    diagnostics.fell_back("starting");
    diagnostics.fell_back("timeout");
    let snapshot = diagnostics.snapshot();
    assert_eq!(snapshot["fallbacks"], 2);
    assert_eq!(snapshot["lastFallback"], "timeout");
}

#[test]
fn a_picture_copied_while_its_stream_is_replaced_is_dropped_and_the_request_waits() {
    thread_local! {
        static REPLACED: std::cell::RefCell<Option<Arc<Slot>>> =
            const { std::cell::RefCell::new(None) };
    }
    let slot = Arc::new(Slot::default());
    REPLACED.set(Some(slot.clone()));
    // The worker replaces the stream while the copy runs.
    let callback = Callback {
        guard: |_| {
            REPLACED.with_borrow(|slot| {
                slot.as_ref()
                    .unwrap()
                    .generation
                    .fetch_add(1, Ordering::AcqRel)
            });
            Ok(())
        },
        ..Callback::new(key(), slot.clone(), 0)
    };
    let t = checkpoint();
    callback.sample(&stamped(SCFrameStatus::Complete, t + 1));
    let reply = asked(&slot, 1, t + 2);
    heard_long_ago(&callback, SILENCE);
    callback.silent(1);
    assert!(unanswered(&reply), "the new stream answers it");
    assert!(!slot.stopping());
    assert!(slot.failure().is_none());
    assert_eq!(slot.diagnostics.snapshot()["reusedFrames"], 0);
}

#[test]
fn an_answer_settled_after_its_stream_was_invalidated_neither_lands_nor_fails_the_request() {
    let slot = Arc::new(Slot::default());
    let (callback, t) = streaming(&slot, 0);
    let reply = asked(&slot, 1, t + 1);
    // The worker invalidates the stream after the copy and before it lands.
    slot.invalidate();
    callback.settle(Ok(Some((1, shot(7)))));
    callback.settle(Err(Error::new(Code::SessionChanged, "too late")));
    assert!(unanswered(&reply), "the new stream answers it");
    assert!(!slot.stopping());
    assert!(slot.failure().is_none());
    assert!(callback.active.load(Ordering::Acquire));
}

#[test]
fn a_replaced_streams_late_stop_report_never_fails_its_replacement() {
    let slot = Arc::new(Slot::default());
    let (callback, t) = streaming(&slot, 0);
    let reply = asked(&slot, 1, t + 1);
    callback.stopped(|| {
        // The worker replaces the stream while the stop is being checked.
        slot.invalidate();
        Ok(())
    });
    assert!(unanswered(&reply), "the new stream answers it");
    assert!(!slot.stopping());
    assert!(slot.failure().is_none());
}

#[test]
fn only_the_first_request_after_a_recorder_restart_waits_longer() {
    let slot = Slot::default();
    let now = Instant::now();
    let roughly = |wait: Duration, expected: Duration| {
        assert!(
            wait <= expected && wait + Duration::from_millis(50) > expected,
            "{wait:?}"
        );
    };
    roughly(Slot::wait_after(now, slot.take_restarted()), WAIT);
    slot.restarted.store(true, Ordering::Release);
    roughly(Slot::wait_after(now, slot.take_restarted()), RESTARTED_WAIT);
    roughly(Slot::wait_after(now, slot.take_restarted()), WAIT);
}

#[test]
fn a_request_held_back_before_it_waits_only_for_what_is_left_of_its_time() {
    let slot = Slot::default();
    slot.restarted.store(true, Ordering::Release);
    let asked = Instant::now() - Duration::from_millis(300);
    assert!(
        Slot::wait_after(asked, slot.take_restarted())
            <= RESTARTED_WAIT - Duration::from_millis(300)
    );
    let long_ago = Instant::now() - Duration::from_secs(1);
    assert_eq!(
        Slot::wait_after(long_ago, slot.take_restarted()),
        Duration::ZERO,
        "the stream is not waited for"
    );
}

#[test]
fn a_request_that_waited_through_a_window_server_stall_takes_the_streams_late_answer() {
    let diagnostics = Diagnostics::default();
    let (reply, receive) = mpsc::sync_channel(1);
    let (stall_over, ended) = mpsc::sync_channel(1);
    // The stream answers once the stall that held up the check ends.
    let stream = std::thread::spawn(move || {
        ended.recv().unwrap();
        reply.send(Ok(shot(7))).unwrap();
    });
    let check = || {
        stall_over.send(()).unwrap();
        true
    };
    let answer = after_stall(&receive, Duration::from_secs(3600), check, &diagnostics);
    assert_eq!(answer.unwrap().unwrap().rgb, vec![7; 24]);
    assert_eq!(diagnostics.snapshot()["stalls"], 1);
    stream.join().unwrap();
}

#[test]
fn a_request_whose_session_check_was_quick_or_failed_falls_back_without_waiting_longer() {
    let diagnostics = Diagnostics::default();
    let (_reply, receive) = mpsc::sync_channel::<Result<RawShot>>(1);
    // A wait here would outlast the test run; only a stall earns one.
    assert!(after_stall(&receive, Duration::from_secs(3600), || false, &diagnostics).is_none());
    assert_eq!(diagnostics.snapshot()["stalls"], 0);
}

#[test]
fn an_answer_that_lands_during_the_session_check_is_taken_instead_of_a_fallback() {
    let diagnostics = Diagnostics::default();
    let (reply, receive) = mpsc::sync_channel(1);
    let check = || {
        reply.send(Ok(shot(5))).unwrap();
        false
    };
    let answer = after_stall(&receive, Duration::from_secs(3600), check, &diagnostics);
    assert_eq!(answer.unwrap().unwrap().rgb, vec![5; 24]);
    assert_eq!(diagnostics.snapshot()["stalls"], 0);
}

fn proven(proof: Proof) -> Vec<u8> {
    match proof {
        Proof::Proven(picture) => picture.unwrap().rgb.to_vec(),
        Proof::Waiting => panic!("still waiting"),
        Proof::Never => panic!("never proven"),
    }
}

fn waiting(proof: &Proof) -> bool {
    matches!(proof, Proof::Waiting)
}

#[test]
fn a_one_shot_picture_is_given_only_by_a_sample_stamped_after_it_was_asked() {
    let slot = Arc::new(Slot::default());
    let (callback, t) = streaming(&slot, 0);
    callback.sample(&stamped(SCFrameStatus::Complete, t + 1));
    assert!(waiting(&callback.picture_after(t + 2, whole())));
    callback.sample(&stamped(SCFrameStatus::Idle, t + 2));
    assert!(
        waiting(&callback.picture_after(t + 2, whole())),
        "stamped at the moment asked, not after"
    );
    callback.sample(&stamped(SCFrameStatus::Idle, t + 3));
    assert_eq!(proven(callback.picture_after(t + 2, whole())), picture());
    assert_eq!(slot.diagnostics.snapshot()["reusedFrames"], 0);
}

#[test]
fn a_still_screens_silence_never_proves_a_one_shot_picture() {
    let slot = Arc::new(Slot::default());
    let (callback, t) = streaming(&slot, 0);
    callback.sample(&stamped(SCFrameStatus::Complete, t + 1));
    heard_long_ago(&callback, RENEW);
    assert!(waiting(&callback.picture_after(checkpoint(), whole())));
}

#[test]
fn a_one_shot_picture_waits_while_the_stream_has_no_picture() {
    let slot = Arc::new(Slot::default());
    let (callback, t) = streaming(&slot, 0);
    callback.sample(&marked(SCFrameStatus::Blank, Some(t + 1)));
    assert!(waiting(&callback.picture_after(t, whole())));
    callback.sample(&stamped(SCFrameStatus::Complete, t + 2));
    assert_eq!(proven(callback.picture_after(t, whole())), picture());
}

#[test]
fn a_one_shot_picture_never_waits_on_the_sample_queue() {
    let slot = Arc::new(Slot::default());
    let (callback, t) = streaming(&slot, 0);
    callback.sample(&stamped(SCFrameStatus::Complete, t + 1));
    callback.sample(&stamped(SCFrameStatus::Idle, t + 3));
    let holding = callback.newest.lock().unwrap();
    assert!(waiting(&callback.picture_after(t + 2, whole())));
    drop(holding);
    assert_eq!(proven(callback.picture_after(t + 2, whole())), picture());
}

#[test]
fn a_replaced_or_stale_stream_gives_no_one_shot_picture() {
    let slot = Arc::new(Slot::default());
    let (callback, t) = streaming(&slot, 0);
    callback.sample(&stamped(SCFrameStatus::Complete, t + 1));
    proven_long_ago(&callback, SILENT_RENEW);
    assert!(matches!(callback.picture_after(t, whole()), Proof::Never));

    let slot = Arc::new(Slot::default());
    let (callback, t) = streaming(&slot, 0);
    callback.sample(&stamped(SCFrameStatus::Complete, t + 2));
    slot.invalidate();
    assert!(matches!(callback.picture_after(t, whole()), Proof::Never));
}

#[test]
fn a_one_shot_picture_leaves_the_streams_own_request_waiting() {
    let slot = Arc::new(Slot::default());
    let (callback, t) = streaming(&slot, 0);
    callback.sample(&stamped(SCFrameStatus::Complete, t + 1));
    let reply = asked(&slot, 1, t + 5);
    callback.sample(&stamped(SCFrameStatus::Idle, t + 3));
    assert_eq!(proven(callback.picture_after(t + 2, whole())), picture());
    assert!(unanswered(&reply));
    assert!(slot.pending.lock().unwrap().is_some());
    callback.sample(&stamped(SCFrameStatus::Idle, t + 6));
    assert_eq!(reply.recv().unwrap().unwrap().rgb, picture());
}

#[test]
fn a_sample_stamped_ahead_but_received_before_the_ask_proves_no_one_shot_picture() {
    let slot = Arc::new(Slot::default());
    let (callback, t) = streaming(&slot, 0);
    callback.sample(&stamped(SCFrameStatus::Complete, t + 1));
    let asked = checkpoint();
    // Its display time is a moment after the ask, but it came before it.
    callback.stamped.store(asked + 1_000, Ordering::Release);
    callback.received.store(asked - 1, Ordering::Release);
    assert!(
        waiting(&callback.picture_after(asked, whole())),
        "the screen may have changed since it came"
    );
    callback.received.store(asked + 1, Ordering::Release);
    assert_eq!(proven(callback.picture_after(asked, whole())), picture());
}

#[test]
fn a_sample_that_came_before_the_ask_proves_no_one_shot_picture_however_late_it_is_read() {
    let slot = Arc::new(Slot::default());
    let (callback, t) = streaming(&slot, 0);
    callback.sample(&stamped(SCFrameStatus::Complete, t + 1));
    let came = checkpoint();
    let asked = came + 1;
    // Its callback began before the ask, then waited for the picture's lock
    // until after it; its display time is a moment ahead of the ask.
    let late = stamped(SCFrameStatus::Idle, asked + 1);
    let _ = callback.answer(&late, came);
    assert!(waiting(&callback.picture_after(asked, whole())));
}

#[test]
fn a_stop_screencapturekit_confirms_in_its_usual_time_is_confirmed() {
    let slot = Arc::new(Slot::default());
    let generation = preparing(&slot, FOREVER);
    slot.advance(Event::Opened { generation });
    let answering = slot.clone();
    // ScreenCaptureKit takes 170-200 ms, sometimes a little more.
    let confirming = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(250));
        answering.advance(Event::StopConfirmed { generation });
    });
    stop_native(&slot, Event::Stop, STOP_WAIT).unwrap();
    confirming.join().unwrap();
}

#[test]
fn a_one_shot_picture_is_cut_from_the_streams_own_pixels() {
    let slot = Arc::new(Slot::default());
    let (callback, t) = streaming(&slot, 0);
    callback.sample(&stamped(SCFrameStatus::Complete, t + 1));
    let bottom = Shape {
        area: Some(Area {
            x: 0,
            y: 1,
            width: 4,
            height: 1,
        }),
        width: 4,
        height: 1,
    };
    match callback.picture_after(t, bottom) {
        Proof::Proven(shot) => {
            let shot = shot.unwrap();
            assert_eq!((shot.width, shot.height), (4, 1));
            assert_eq!(shot.rgb.as_ref(), [0, 0, 255].repeat(4));
            assert_eq!(shot.scale, 2.0, "the display's own pixels per point");
        }
        _ => panic!("not proven"),
    }
}

#[test]
fn a_still_streams_picture_is_not_given_without_a_sample_after_it_was_asked() {
    let slot = Arc::new(Slot::default());
    let (callback, t) = streaming(&slot, 0);
    callback.sample(&stamped(SCFrameStatus::Complete, t + 1));
    let asked = checkpoint();
    heard_long_ago(&callback, SILENCE);
    assert!(
        waiting(&callback.picture_after(asked, whole())),
        "silence alone proves nothing"
    );
    // An unchanged sample after the ask, as a nudge brings, proves it.
    callback.sample(&stamped(SCFrameStatus::Idle, asked + 1));
    assert_eq!(proven(callback.picture_after(asked, whole())), picture());
}

#[test]
fn a_lagging_streams_silence_answers_no_request() {
    let slot = Arc::new(Slot::default());
    let (callback, t) = streaming(&slot, 0);
    callback.sample(&stamped(SCFrameStatus::Complete, t + 1));
    callback.lag.store(
        ticks(TIMELY) + ticks(Duration::from_millis(1)),
        Ordering::Release,
    );
    heard_long_ago(&callback, SILENCE);
    let reply = asked(&slot, 1, t + 1);
    callback.silent(1);
    assert!(unanswered(&reply), "left to a sample");
}

#[test]
fn the_late_picture_never_waits_on_the_sample_queue() {
    let slot = Arc::new(Slot::default());
    let (callback, t) = streaming(&slot, 0);
    callback.sample(&stamped(SCFrameStatus::Complete, t + 10));
    let held = callback.newest.lock().unwrap();
    assert!(callback.late(t + 5, whole()).is_none());
    drop(held);
    assert!(callback.late(t + 5, whole()).is_some());
}

#[test]
fn the_late_newest_picture_answers_only_when_it_is_at_most_a_moment_old() {
    let slot = Arc::new(Slot::default());
    let (callback, t) = streaming(&slot, 0);
    callback.sample(&stamped(SCFrameStatus::Complete, t + 10));
    assert!(
        callback.late(t + 20, whole()).is_none(),
        "stamped before the bound"
    );
    assert_eq!(
        callback.late(t + 5, whole()).unwrap().unwrap().rgb.as_ref(),
        picture()
    );
    slot.invalidate();
    assert!(
        callback.late(t + 5, whole()).is_none(),
        "never from a replaced stream"
    );
}

#[test]
fn only_a_picture_the_source_admitted_may_open_the_stream_and_only_while_it_runs() {
    assert!(!may_open());
    assert!(opening(may_open));
    assert!(!may_open(), "the permission ends with the picture");
    assert!(opening(|| opening(may_open)), "a nested picture keeps it");
    assert!(!may_open());
}

#[test]
fn only_one_ask_to_open_a_stream_waits_at_a_time_beside_a_frame_request() {
    let (messages, incoming) = mpsc::sync_channel(2);
    let worker = Worker {
        messages,
        slot: Arc::new(Slot::default()),
    };
    let wanted = Arc::new(AtomicBool::new(true));
    assert!(worker.open(&key(), &wanted));
    assert!(worker.open(&key(), &wanted), "one waits already");
    let (frame, _reply) = request(1);
    assert!(
        worker.messages.try_send(Message::Capture(frame)).is_ok(),
        "a frame request still finds room"
    );
    assert!(matches!(incoming.try_recv(), Ok(Message::Open(..))));
    assert!(matches!(incoming.try_recv(), Ok(Message::Capture(_))));
    assert!(incoming.try_recv().is_err());
    worker.slot.opening.store(false, Ordering::Release);
    assert!(
        worker.open(&key(), &wanted),
        "asked again once the worker took it"
    );
    assert!(matches!(incoming.try_recv(), Ok(Message::Open(..))));
}

#[test]
fn a_frame_request_counts_as_waiting_only_while_it_is_alive_and_has_waited() {
    let slot = Slot::default();
    assert!(!slot.waiting(NUDGE_AFTER), "nothing asked");
    let (mut pending, _reply) = request(1);
    pending.made = Instant::now() - NUDGE_AFTER;
    slot.begin(pending);
    assert!(slot.waiting(NUDGE_AFTER));
    assert!(!slot.waiting(NUDGE_AFTER * 4), "not that long yet");
    slot.cancel();
    assert!(!slot.waiting(NUDGE_AFTER));
}

#[test]
fn an_ask_to_open_a_stream_holds_only_while_its_picture_runs_and_no_stop_is_under_way() {
    let slot = Slot::default();
    let wanted = Arc::new(AtomicBool::new(true));
    assert!(slot.opens_for(&wanted));
    slot.stop();
    assert!(!slot.opens_for(&wanted), "a stop is under way");
    slot.advance(Event::Drained);
    assert!(slot.opens_for(&wanted));
    drop(Ended(wanted.clone()));
    assert!(
        !slot.opens_for(&wanted),
        "the picture ended: a stop may have come and gone since"
    );
}

#[test]
fn a_pictures_ask_to_replace_the_stream_waits_for_frame_requests_and_its_interval() {
    let slot = Slot::default();
    let wanted = Arc::new(AtomicBool::new(true));
    *slot.renew.lock().unwrap() = Some((key(), wanted.clone()));
    let (pending, _reply) = request(1);
    slot.begin(pending);
    assert!(slot.renewal().is_none(), "a frame request waits");
    assert!(slot.renew.lock().unwrap().is_some(), "the ask is kept");
    slot.cancel();
    assert!(slot.renewal() == Some(key()));
    assert!(slot.renew.lock().unwrap().is_none(), "taken once");
    assert!(!slot.may_renew());
    *slot.renew.lock().unwrap() = Some((key(), wanted.clone()));
    assert!(slot.renewal().is_none(), "not again within its interval");
    *slot.renewed.lock().unwrap() = Some(Instant::now() - RENEW_EVERY);
    assert!(slot.may_renew());
    *slot.renew.lock().unwrap() = Some((key(), wanted.clone()));
    drop(Ended(wanted));
    assert!(slot.renewal().is_none(), "its picture has ended");
}

#[test]
fn a_frame_request_already_sent_puts_a_replacement_off_and_one_sent_after_waits_longer() {
    let slot = Slot::default();
    let wanted = Arc::new(AtomicBool::new(true));
    *slot.renew.lock().unwrap() = Some((key(), wanted.clone()));
    slot.queued.fetch_add(1, Ordering::SeqCst);
    assert!(slot.renewal().is_none(), "a frame request is on its way");
    assert!(slot.renew.lock().unwrap().is_some(), "the ask is kept");
    slot.queued.fetch_sub(1, Ordering::SeqCst);
    assert!(slot.renewal() == Some(key()));
    assert!(
        slot.take_restarted(),
        "the next frame waits for the new stream's first picture"
    );
}

#[test]
fn a_stream_being_replaced_or_started_is_waited_for() {
    let slot = Slot::default();
    assert!(!slot.restarting());
    slot.advance(Event::Replace);
    assert!(slot.restarting());
    slot.advance(Event::Stop);
    assert!(!slot.restarting());
    slot.advance(Event::Drained);
    preparing(&slot, FOREVER);
    assert!(slot.restarting());
}
