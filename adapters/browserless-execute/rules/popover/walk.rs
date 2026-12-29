//! Preorder traversal shared by focus, invoker and selector searches.
//! JS keeps one snapshot of live children per level. The worker keeps only
//! indices. A callback may run another complete search before resuming this one.
use super::{ASCEND, DONE, LIMIT, SHADOW, VISIT};
use std::cell::RefCell;
use std::ops::Range;

struct Level {
    children: Range<usize>,
    shadow: bool,
}
struct Walk {
    levels: Vec<Level>,
    shadows: bool,
    action: u32,
}
impl Walk {
    fn next(&self) -> u32 {
        match self.levels.last() {
            None => DONE,
            Some(level) if level.children.is_empty() => ASCEND,
            Some(_) => LIMIT,
        }
    }
    fn sibling(&mut self) -> u32 {
        if let Some(level) = self.levels.last_mut() {
            level.children.next();
        }
        self.next()
    }
    fn after_light(&mut self) -> u32 {
        if self.shadows { SHADOW } else { self.sibling() }
    }
    fn step(&mut self, answer: usize) -> u32 {
        self.action = match self.action {
            LIMIT if answer == 0 => VISIT,
            LIMIT => self.after_light(),
            VISIT | SHADOW if answer > 0 => {
                self.levels.push(Level {
                    children: 0..answer,
                    shadow: self.action == SHADOW,
                });
                LIMIT
            }
            VISIT => self.after_light(),
            SHADOW => self.sibling(),
            ASCEND => {
                let shadow = self.levels.pop().is_some_and(|l| l.shadow);
                if self.levels.is_empty() {
                    DONE
                } else if shadow {
                    self.sibling()
                } else {
                    self.after_light()
                }
            }
            _ => DONE,
        };
        self.action
    }
}
thread_local! {
    static WALKS:RefCell<Vec<Walk>>=const{RefCell::new(Vec::new())};
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_popover_walk(count: usize, shadows: bool) -> u32 {
    WALKS.with_borrow_mut(|walks| {
        let mut walk = Walk {
            levels: vec![Level {
                children: 0..count,
                shadow: false,
            }],
            shadows,
            action: DONE,
        };
        walk.action = walk.next();
        let action = walk.action;
        walks.push(walk);
        action
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_popover_child() -> usize {
    WALKS.with_borrow(|walks| {
        walks
            .last()
            .and_then(|w| w.levels.last())
            .map_or(0, |l| l.children.start)
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_popover_visit(answer: usize) -> u32 {
    WALKS.with_borrow_mut(|walks| walks.last_mut().map_or(DONE, |w| w.step(answer)))
}
#[unsafe(no_mangle)]
pub extern "C" fn dui_popover_leave() {
    WALKS.with_borrow_mut(|walks| {
        walks.pop();
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn skip_light_subtree_but_visit_shadow_after_scope_limit() {
        assert_eq!(dui_popover_walk(2, true), LIMIT);
        assert_eq!(dui_popover_visit(1), SHADOW);
        assert_eq!(dui_popover_visit(1), LIMIT);
        assert_eq!(dui_popover_visit(0), VISIT);
        assert_eq!(dui_popover_visit(0), SHADOW);
        assert_eq!(dui_popover_visit(0), ASCEND);
        assert_eq!(dui_popover_visit(0), LIMIT);
        assert_eq!(dui_popover_child(), 1);
        assert_eq!(dui_popover_visit(0), VISIT);
        assert_eq!(dui_popover_visit(1), LIMIT);
        assert_eq!(dui_popover_visit(1), SHADOW);
        assert_eq!(dui_popover_visit(0), ASCEND);
        assert_eq!(dui_popover_visit(0), SHADOW);
        assert_eq!(dui_popover_visit(0), ASCEND);
        assert_eq!(dui_popover_visit(0), DONE);
        dui_popover_leave();
    }
    #[test]
    fn nested_early_return_resumes_outer_cursor() {
        assert_eq!(dui_popover_walk(2, false), LIMIT);
        assert_eq!(dui_popover_visit(1), LIMIT);
        assert_eq!(dui_popover_walk(1, false), LIMIT);
        assert_eq!(dui_popover_visit(0), VISIT);
        dui_popover_leave();
        assert_eq!(dui_popover_child(), 1);
        assert_eq!(dui_popover_visit(1), ASCEND);
        assert_eq!(dui_popover_visit(0), DONE);
        dui_popover_leave();
    }
}
