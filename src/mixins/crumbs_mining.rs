// No crumbs of a block on the farms, when asked.
fn hql_crumbs_mining(pos: [i32; 3]) -> ::core::ops::ControlFlow<()> {
    let _ = pos;
    if ::hql::hides_crumbs() { ::core::ops::ControlFlow::Break(()) } else { ::core::ops::ControlFlow::Continue(()) }
}
