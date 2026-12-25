//! Offline checks for a host-supplied installation. No writes or review calls.
use super::*;
pub fn exercise(
    a: &Access,
    repo: &Repository,
    branch: &str,
    file: &str,
    expected: &[u8],
) -> Reply<()> {
    let c = ExecutionControl::default();
    check(a.repositories(&c)?.contains(repo))?;
    let r = a.resolve(repo, branch, &c)?;
    let refs = a.refs(repo, &c)?;
    let page = a.page(&repo.id, refs.clone(), 1, None)?;
    if refs.len() > 1 {
        let next = page.next.as_deref().ok_or(Failure::Invalid)?;
        check(a.page(&repo.id, refs.clone(), 1, Some(next))?.items == refs[1..2])?;
        check(matches!(
            a.page("other-scope", refs, 1, Some(next)),
            Err(Failure::Stale)
        ))?;
    }
    check(a.resolve(repo, "absent-conformance-ref", &c) == Err(Failure::Missing))?;
    let tree = a.tree(repo, &r.commit, &c)?;
    check(tree.read(file, &c)? == expected && tree.read("../private", &c).is_err())?;
    c.cancel();
    check(tree.read(file, &c) == Err(Failure::Cancelled))
}
