//! What: This file is responsible for the rule that groups the pages in the Trash into branches.
//! Why: the user moved one page to the Trash, and the pages inside it went with it. A list of all of
//! them would hide the page that the user looks for.
//! How: the pages of one step have the same time. A page is the top of a branch when the page above it
//! is not in the Trash, or went there in another step. The branch of an older step inside it is a row
//! of its own, thus the user can restore it alone.

use std::collections::{HashMap, HashSet};

use crate::{Page, PageId, TrashedPage, pages::model::time};

/// The branches of `pages`, all the pages in the Trash with the time that each went there. They keep the
/// order of `pages`. A branch is in the answer when `matches` takes the title of one of its pages.
pub(in crate::pages) fn branches(
    pages: &[(Page, i64)],
    mut matches: impl FnMut(&str) -> bool,
) -> Vec<TrashedPage> {
    let times: HashMap<PageId, i64> = pages.iter().map(|(page, time)| (page.id, *time)).collect();
    let mut children: HashMap<PageId, Vec<&(Page, i64)>> = HashMap::new();
    for page in pages {
        if let Some(parent) = page.0.parent {
            children.entry(parent).or_default().push(page);
        }
    }
    let mut branches = Vec::new();
    for (page, at) in pages {
        if page.parent.and_then(|parent| times.get(&parent)) == Some(at) {
            continue;
        }
        let mut found = (!matches(&page.title)).then_some(None);
        let mut step = vec![page.id];
        // The pages below the page, each with whether it went in the same step as the page. The set also
        // ends a loop of damaged rows.
        let mut seen = HashSet::from([page.id]);
        let mut waiting = vec![(page.id, true)];
        while let Some((id, with_page)) = waiting.pop() {
            for (child, time) in children.get(&id).into_iter().flatten() {
                if !seen.insert(child.id) {
                    continue;
                }
                let with_page = with_page && time == at;
                if with_page {
                    step.push(child.id);
                    if found == Some(None) && matches(&child.title) {
                        found = Some(Some(child.title.clone()));
                    }
                }
                waiting.push((child.id, with_page));
            }
        }
        if found == Some(None) {
            continue;
        }
        branches.push(TrashedPage {
            page: page.clone(),
            trashed: time(*at),
            step,
            inside: seen.len() - 1,
            found: found.flatten(),
        });
    }
    branches
}
