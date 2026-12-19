use super::*;
use std::cell::Cell;

fn sample() -> Queue {
    Queue { name: "Test".into(), info: "Inkjet".into(), state: 3, accepting_jobs: true, is_default: true, is_class: false }
}
fn a4() -> MediaSize {
    MediaSize { key: "A4".into(), label: "A4".into(), width: 595.28, height: 841.89 }
}
fn example() -> Value {
    snapshot(&sample(), "usb://test", &a4(), [10., 20., 30., 40.]).unwrap()
}

#[test]
fn asymmetric_edges_rotate_with_the_page_and_never_leak_the_device_uri() {
    let pg = example();
    assert_eq!(pg["paper"], json!([841.89, 595.28]));
    assert_eq!(pg["printable"], json!([20., 10., 781.89, 555.28]));
    assert!(!pg.to_string().contains("usb://test"));
    assert_ne!(pg, snapshot(&sample(), "usb://other", &a4(), [10., 20., 30., 40.]).unwrap());
}

#[test]
fn only_accepting_physical_a4_queues_with_measured_margins() {
    let allowed = |q: &Queue, uri: &str, size: &MediaSize, m| snapshot(q, uri, size, m).is_some();
    for q in [
        Queue { is_class: true, ..sample() },
        Queue { state: 5, ..sample() },
        Queue { accepting_jobs: false, ..sample() },
        Queue { info: "PDF Writer".into(), ..sample() },
        Queue { name: "Fax".into(), ..sample() },
        Queue { name: "-d".into(), ..sample() },
    ] {
        assert!(!allowed(&q, "usb://test", &a4(), [0.; 4]));
    }
    for uri in ["file:///tmp/out", "cups-pdf:/", "ipp://", "ipp:///placeholder", "ipp://invalid printer", "fax://test", "unknown:"] {
        assert!(!allowed(&sample(), uri, &a4(), [0.; 4]));
    }
    for stock in [
        MediaSize { width: 612., height: 792., ..a4() },
        MediaSize { width: 841.89, height: 595.28, ..a4() },
        MediaSize { key: "A4,other".into(), ..a4() },
        MediaSize { height: f64::NAN, ..a4() },
    ] {
        assert!(!allowed(&sample(), "dnssd://test", &stock, [0.; 4]));
    }
    for m in [[f64::NAN; 4], [0., 0., 0., -1.], [300., 0., 300., 0.], [0., 900., 0., 0.]] {
        assert!(!allowed(&sample(), "dnssd://test", &a4(), m));
    }
    assert!(allowed(&sample(), "dnssd://test", &a4(), [0.; 4]));
}

fn job() -> PrintJob {
    PrintJob {
        pdf: b"%PDF-1.4".to_vec(),
        printer: Some("Test".into()),
        copies: 1,
        title: "synthetic".into(),
        server: None,
        paper: (841.89, 595.28),
        landscape: true,
    }
}

#[test]
fn reject_changes_before_reservation_and_never_retry_a_lost_reply() {
    let count = Cell::new(0);
    let reserve = || {
        count.set(count.get() + 1);
        Ok(())
    };
    let send = |_: &[u8], _: &craft_print::Job| {
        assert_eq!(count.get(), 1);
        count.set(count.get() + 1);
        Err(Failure::Unknown)
    };
    let current = example();
    for key in ["printer", "paper", "media", "printable", "device"] {
        let mut changed = current.clone();
        changed[key] = Value::Null;
        assert_eq!(submit_checked(&current, &job(), || Ok(changed), reserve, send), Err(Failure::Changed));
    }
    for changed in [
        PrintJob { server: Some("remote".into()), ..job() },
        PrintJob { copies: 2, ..job() },
        PrintJob { landscape: false, ..job() },
        PrintJob { printer: None, ..job() },
        PrintJob { paper: (792., 612.), ..job() },
    ] {
        assert_eq!(submit_checked(&current, &changed, || Ok(current.clone()), reserve, send), Err(Failure::Changed));
    }
    assert_eq!(submit_checked(&current, &job(), || Err(Failure::Offline), reserve, send), Err(Failure::Offline));
    assert_eq!(submit_checked(&current, &job(), || Ok(current.clone()), || Err("full"), send), Err(Failure::Blocked("full")));
    assert_eq!(count.get(), 0);
    assert_eq!(submit_checked(&current, &job(), || Ok(current.clone()), reserve, send), Err(Failure::Unknown));
    assert_eq!(count.get(), 2);
}

#[test]
fn use_one_exact_landscape_pdf_no_second_fit() {
    let current = example();
    let send = |pdf: &[u8], job: &craft_print::Job| {
        assert!(pdf.starts_with(b"%PDF-"));
        assert_eq!(job.copies, 1);
        assert_eq!(job.printer.as_deref(), Some("Test"));
        let args = craft_print::lp_args(job);
        for option in
            ["number-up=1", "orientation-requested=4", "media=A4", "fit-to-page=false", "print-scaling=none", "sides=one-sided", "job-sheets=none,none"]
        {
            assert!(args.iter().any(|a| a == option), "{option}");
        }
        Ok(())
    };
    assert_eq!(submit_checked(&current, &job(), || Ok(current.clone()), || Ok(()), send), Ok(()));
}

#[test]
fn disabled_or_misoriented_page_cannot_reach_device() {
    let p = json!({"orientation":"landscape","tokapenA4":true});
    assert!(super::super::page_of_printer(&p, true).unwrap_err().to_string().contains("disabled"));
    assert!(super::super::page_of_printer(&json!({"orientation":"portrait","tokapenA4":true}), false).is_err());
}

#[test]
fn scheduler_is_local_even_when_lpstat_omits_ipv6_brackets() {
    for local in ["/private/var/run/cupsd", "localhost:631", "127.0.0.1:631", "[::1]:631", "::1:631"] {
        assert!(local_server(local).is_some(), "{local}");
    }
    for remote in ["/private/tmp/other", "localhost:8631", "localhost.example:631", "192.0.2.1:631", "::1:8631", "[2001:db8::1]:631"] {
        assert!(local_server(remote).is_none(), "{remote}");
    }
}

#[test]
fn only_an_explicit_refusal_can_offer_an_alternative_after_reservation() {
    use craft_print::submission::Failure as Native;
    let current = example();
    for (outcome, expected) in [
        (Native::NotSubmitted { message: "internal".into(), status: None }, Failure::Offline),
        (Native::OutcomeUnknown { message: "internal".into(), status: None, receipt: None }, Failure::Unknown),
    ] {
        let reserved = Cell::new(false);
        let result = submit_checked(
            &current,
            &job(),
            || Ok(current.clone()),
            || {
                reserved.set(true);
                Ok(())
            },
            |_, _| {
                assert!(reserved.get());
                Err(classify(outcome))
            },
        );
        assert_eq!(result, Err(expected));
    }
}
