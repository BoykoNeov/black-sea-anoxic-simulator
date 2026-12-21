//! Parallel column stepping (native only; WASM sequential).
//! Bit-identical: each column independent within a phase.
//! Main thread takes a share; work assigned in small blocks
//! round-robin (strided) so deep/shallow cells balance; thread
//! count capped at 8 where imbalance/overhead starts hurting.

pub fn threads() -> usize {
    #[cfg(target_arch = "wasm32")]
    { 1 }
    #[cfg(not(target_arch = "wasm32"))]
    {
        std::thread::available_parallelism()
            .map(|v| v.get()).unwrap_or(1).min(8)
    }
}

pub fn par_for_each_indexed_mut<T, F>(items: &mut [T], f: F)
where
    T: Send,
    F: Fn(usize, &mut T) + Sync,
{
    let t = threads();
    if t <= 1 || items.len() < 16 {
        for (i, it) in items.iter_mut().enumerate() { f(i, it); }
        return;
    }
    // Strided blocks: block b goes to worker b % t.
    let block = (items.len() / (t * 4)).max(1);
    let mut groups: Vec<Vec<(usize, &mut T)>> =
        (0..t).map(|_| Vec::new()).collect();
    for (i, it) in items.iter_mut().enumerate() {
        groups[(i / block) % t].push((i, it));
    }
    let mut groups = groups.into_iter();
    let main_group = groups.next().unwrap();
    std::thread::scope(|s| {
        for g in groups {
            let f = &f;
            s.spawn(move || {
                for (i, it) in g { f(i, it); }
            });
        }
        for (i, it) in main_group { f(i, it); }
    });
}

pub fn par_for_each_mut<T, F>(items: &mut [T], f: F)
where
    T: Send,
    F: Fn(&mut T) + Sync,
{
    par_for_each_indexed_mut(items, |_, it| f(it));
}
