use super::*;
pub(super) const INFO: TechniqueInfo = technique!(
    "nested_trial",
    7,
    "入れ子の仮置き",
    "Nested trial",
    "仮置きの中でさらに仮置きする。",
    "Try another state inside a trial."
);

#[test]
fn nested_trial_is_sound() {
    let p = crate::puzzlink::parse("shakashaka/6/6/ggg1ggggg2ggg22gggggggggggg2ggg1g0g1").unwrap();
    let c = crate::count_solutions(&p, 2, 100_000);
    assert_eq!(c.solutions, 1);
    let answer = c.first.unwrap();
    let partial = solve(
        &p,
        &Limits {
            max_tier: 3,
            ..Default::default()
        },
    );
    assert_eq!(partial.state, State::Stuck);
    let rs = rules(&p);
    let at = incident_rules(&rs, p.len());
    for tier in [6, 7] {
        let mut work = 0;
        let mut trial = Trial {
            p: &p,
            propagation: Propagation {
                rs: &rs,
                at: &at,
                limit: 1_000_000,
            },
            work: &mut work,
        };
        let (next, id, _, _) = trial.try_states(&partial.cells, tier, None).unwrap();
        assert_eq!(id.tier, tier);
        assert!(next.iter().zip(&partial.cells).all(|(&n, &o)| n & o == n));
        assert!(next.iter().zip(&answer).all(|(&m, &v)| m & (1 << v) != 0));
        assert_ne!(next, partial.cells);
    }
}
