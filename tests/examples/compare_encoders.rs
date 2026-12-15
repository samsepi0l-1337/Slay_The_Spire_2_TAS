use super::*;
use proptest::prelude::*;
use sts2_tas::snapshot::Snapshot;

proptest! {
    // 3f400d9, fc45213: incomplete runs must not shift another character's holdout.
    #[test]
    fn finished_runs_split_per_character(n in 5usize..21, interrupted in 0usize..5) {
        let mut rows = Vec::new();
        let mut expected = Vec::new();
        for i in 0..n {
            for character in ["IRONCLAD","SILENT"] {
                let mut snapshot = Snapshot::default();
                snapshot.player.character = Some(character.into());
                let mut row = Record {run: format!("{character}:{i}"), snapshot, chosen: 0, reward: 1., done: false};
                for _ in 0..interrupted {
                    rows.push(Record {run:"interrupted".into(), reward:99., ..row.clone()});
                }
                rows.push(row.clone());
                row.reward = rows.len() as f32;
                row.done = true;
                if (i+1).is_multiple_of(5) {
                    expected.extend([1. + GAMMA * row.reward, row.reward]);
                }
                rows.push(row);
            }
        }
        let (train, test, runs) = split(rows);
        prop_assert_eq!(runs, n * 2);
        prop_assert_eq!(train.len()+test.len(), n * 4);
        prop_assert_eq!(test.iter().map(|s|s.ret).collect::<Vec<_>>(), expected);
    }
}
