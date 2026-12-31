// ═══════════════════════════════════════════════════════════════════════
//  bazus · casefile / tests / recordings
//  Real PCs, really broken, remembered so the same miss cannot come back.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════
//!
//! Stories in the fault lab are written by the same person as the rules.
//! These recordings are not: Windows wrote them while a live fault ran.

use std::path::Path;

use bazus_engine::investigate;
use bazus_lab::{expected_here, judge, load, Mark};

#[test]
fn every_recording_of_a_real_fault_is_judged_right() {
    let lab = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../lab");
    let faults = load(&lab.join("faults")).unwrap();
    let mut heard = 0;
    for entry in std::fs::read_dir(lab.join("recordings")).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|kind| kind != "bazuscase") {
            continue;
        }
        // "09-backup-meets-scan.bazuscase" is a recording of fault 9.
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        let number: u8 = name[..2].parse().unwrap();
        let fault = faults.iter().find(|f| f.number == number).unwrap();
        let records = bazus_casefile::read(&path).unwrap().records;
        let history_from = records.iter().map(|r| r.at()).min().unwrap();
        let findings = investigate(&records);
        let expected = expected_here(fault.live.as_ref().unwrap(), &findings, history_from);
        assert_eq!(judge(Some(&expected), &findings), Mark::Right, "{name}: {findings:#?}");
        heard += 1;
    }
    assert!(heard > 0, "the recordings are gone");
}
