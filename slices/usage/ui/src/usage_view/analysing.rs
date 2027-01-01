//! Runs an analysis, and takes in what it tells.

use std::sync::Arc;
use std::time::SystemTime;

use gpui_kit::{AppContext as _, Context, Task, UniformListScrollHandle};
use onyx_ui::sentence;
use onyx_usage::{News, Outline, Progress, Scan, UsageTree};

use super::target::Target;
use super::{Analysed, Page, UsageView};
use crate::chart_view::{ChartView, Chosen};

/// An analysis that runs.
pub(super) struct Working {
    pub(super) target: Target,
    pub(super) progress: Option<Progress>,
    /// Ends the scan when this is dropped.
    _scan: Scan,
    _news: Task<()>,
}

impl UsageView {
    pub(super) fn start(&mut self, target: Target, cx: &mut Context<Self>) {
        // Only the latest news matter. Nothing comes after the result.
        let (sender, news) = async_channel::bounded(1);
        let scan = Scan::start(target.folder.clone(), move |news| {
            let _ = sender.force_send(news);
        });
        let hearing = cx.spawn(async move |view, cx| {
            while let Ok(news) = news.recv().await {
                if view.update(cx, |view, cx| view.hear(news, cx)).is_err() {
                    return;
                }
            }
        });
        let working = Working {
            target,
            progress: None,
            _scan: scan,
            _news: hearing,
        };
        // A result of the same folder is old now.
        self.kept = None;
        self.turn_to(Page::Working(working), cx);
    }

    fn hear(&mut self, news: News, cx: &mut Context<Self>) {
        let Page::Working(working) = &mut self.page else {
            return;
        };
        match news {
            News::Progress(progress) => {
                working.progress = Some(progress);
                cx.notify();
            }
            News::Done(result) => {
                let target = working.target.clone();
                let page = match result {
                    Ok(tree) => Page::Shown(Box::new(self.analysed(target, tree, cx))),
                    Err(error) => Page::Failed {
                        target,
                        why: sentence(&error.to_string()),
                    },
                };
                self.turn_to(page, cx);
            }
        }
    }

    fn analysed(&self, target: Target, tree: Arc<UsageTree>, cx: &mut Context<Self>) -> Analysed {
        let chart = cx.new(|_| ChartView::new(Arc::clone(&tree), self.form));
        let chosen = cx.subscribe(&chart, |view, _, Chosen(node), cx| {
            view.change(cx, |outline, tree| outline.choose(tree, *node));
        });
        Analysed {
            target,
            at: SystemTime::now(),
            outline: Outline::new(&tree),
            tree,
            chart,
            scroll: UniformListScrollHandle::new(),
            _chosen: chosen,
        }
    }
}
