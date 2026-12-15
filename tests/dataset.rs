mod common;

use std::io::Write;

use common::combat;
use sts2_tas::dataset::{FILE, MAX_BYTES, Record, append, load};

fn record(chosen: usize, done: bool) -> Record {
    Record {
        run: "1:0".into(),
        snapshot: combat(),
        chosen,
        reward: if done { -1.0 } else { 0.0 },
        done,
    }
}

#[test]
fn appends_loads_and_skips_a_torn_line() {
    let dir = tempfile::tempdir().unwrap();
    append(dir.path(), &record(1, false)).unwrap();
    append(dir.path(), &record(0, true)).unwrap();
    let mut file = std::fs::OpenOptions::new()
        .append(true)
        .open(dir.path().join(FILE))
        .unwrap();
    write!(file, "{{\"snapshot\":").unwrap();
    append(dir.path(), &record(2, false)).unwrap();
    let records = load(&dir.path().join(FILE)).unwrap();
    assert_eq!(records.len(), 3, "the record after a torn line survives");
    assert_eq!(records[2].chosen, 2);
    assert_eq!((records[0].chosen, records[1].done), (1, true));
    assert_eq!(records[0].snapshot, combat());
    assert!(load(&dir.path().join("missing.jsonl")).is_err());
}

#[test]
fn rotates_past_the_size_cap() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(FILE);
    std::fs::write(dir.path().join("frames.old.jsonl"), b"previous rotation").unwrap();
    std::fs::File::create(&path)
        .unwrap()
        .set_len(MAX_BYTES + 1)
        .unwrap();
    append(dir.path(), &record(0, false)).unwrap();
    assert_eq!(
        std::fs::metadata(dir.path().join("frames.old.jsonl"))
            .unwrap()
            .len(),
        MAX_BYTES + 1
    );
    assert_eq!(load(&path).unwrap().len(), 1);
}

// fc45213: every interior cut of a 2-, 3- or 4-byte character loses only the torn row.
#[test]
fn append_recovers_after_a_torn_string() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(FILE);
    let mut expected = Vec::new();
    for symbol in ["é", "글", "🂡"] {
        for cut in 1..symbol.len() {
            let mut file = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&path)
                .unwrap();
            file.write_all(br#"{"run":""#).unwrap();
            file.write_all(&symbol.as_bytes()[..cut]).unwrap();
            drop(file);
            append(dir.path(), &record(cut, true)).unwrap();
            expected.push(cut);
        }
    }
    let rows = load(&path).unwrap();
    assert_eq!(
        rows.iter().map(|row| row.chosen).collect::<Vec<_>>(),
        expected
    );
}
