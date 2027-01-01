//! Takes in what the engine tells about the page.

use std::sync::Arc;

use gpui_kit::{
    AppContext as _, ClipboardItem, Context, CursorStyle, PathPromptOptions, RenderImage,
};
use image::{Frame, RgbaImage};
use onyx_core::AbsPath;
use onyx_web::{Address, News, Order, Picture, Pointing, Saved};

use super::asking::Question;
use super::menus::Menu;
use super::notice::Notice;
use super::{WebEvent, WebView};

/// So many pictures without anybody looking, and the page need not draw any more.
const ENOUGH: u8 = 4;

impl WebView {
    pub(crate) fn hear(&mut self, news: News, cx: &mut Context<Self>) {
        match news {
            News::Drawn(picture) => return self.take_picture(picture, cx),
            News::Title(title) => {
                self.title = title.into();
                cx.emit(WebEvent::Changed);
            }
            News::At(target) => {
                if self.target.as_ref() != Some(&target) {
                    self.title = gpui_kit::SharedString::default();
                }
                self.target = Some(target);
                (self.is_address_old, self.trouble) = (true, None);
                cx.emit(WebEvent::Changed);
            }
            News::Loading {
                busy,
                back,
                forward,
            } => {
                self.is_busy = busy;
                self.can_go = (back, forward);
            }
            News::Failed { address, why } => {
                let why = format!("The page could not be loaded: {why}");
                self.fail(&address, &why, cx);
            }
            News::Crashed => {
                self.fail(
                    "The page has broken down",
                    "Loading it again starts it anew.",
                    cx,
                );
            }
            News::Kept(file) => Notice::keep(&mut self.notice, file),
            News::TabWanted(address) => match Address::parse_exact(&address) {
                Some(address) => cx.emit(WebEvent::TabWanted(address)),
                // Other programs start only if the user says so.
                None => self.notice = Some(Notice::Program(address)),
            },
            News::TabCame(tab) => cx.emit(WebEvent::TabCame {
                tab,
                behind: self.meant_behind,
            }),
            News::Done => cx.emit(WebEvent::Done),
            News::Question { kind, text, usual } => {
                self.question = Some(Question::new(kind, text, usual));
            }
            News::Menu { at, width, items } => self.menu = Some(Menu::list(at, width, items)),
            News::MenuGone => self.close_list(),
            News::ContextMenu { link, file } => {
                let link = link.map(|link| self.read_link(link, file));
                self.menu = Some(Menu::context(link));
            }
            News::FilesWanted { several } => Self::ask_for_files(several, cx),
            News::Copied(text) => cx.write_to_clipboard(ClipboardItem::new_string(text)),
            News::Pointing(pointing) => self.cursor = cursor(pointing),
            News::Saved(saved) => self.take_saved(saved, cx),
            News::Found(found) => {
                if let Some(find) = &mut self.find {
                    find.is_missing = !found;
                }
            }
        }
        cx.notify();
    }

    fn take_picture(&mut self, picture: Picture, cx: &mut Context<Self>) {
        let image = RgbaImage::from_raw(picture.width, picture.height, picture.pixels);
        let Some(image) = image else {
            return;
        };
        let image = Arc::new(RenderImage::new(vec![Frame::new(image)]));
        if let Some(before) = self.picture.replace(image) {
            cx.drop_image(before, None);
        }
        self.unseen = self.unseen.saturating_add(1);
        if self.unseen > ENOUGH && self.is_shown {
            self.is_shown = false;
            self.send(Order::Show(false), cx);
        }
        cx.notify();
    }

    fn take_saved(&mut self, saved: Saved, cx: &mut Context<Self>) {
        self.notice = Some(match saved {
            Saved::Began(name) => Notice::Saving(name),
            Saved::Failed(why) => Notice::NotSaved(why),
            Saved::Done(file) => match AbsPath::parse(file) {
                Ok(file) => Notice::Saved(file),
                Err(_) => return,
            },
            Saved::Unnamed { at, name } => {
                let named = cx.background_spawn(async move { onyx_web::finish(&at, &name) });
                cx.spawn(async move |view, cx| {
                    let saved = match named.await {
                        Ok(file) => Saved::Done(file),
                        Err(error) => Saved::Failed(error.to_string()),
                    };
                    // Fails when the tab has closed. The file is there all the same.
                    let _ = view.update(cx, |view, cx| view.take_saved(saved, cx));
                })
                .detach();
                return;
            }
        });
        cx.notify();
    }

    fn ask_for_files(several: bool, cx: &mut Context<Self>) {
        let asked = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: several,
            prompt: None,
        });
        cx.spawn(async move |view, cx| {
            let files = match asked.await {
                Ok(Ok(Some(files))) => files,
                // Without an answer the page would wait for ever.
                Ok(Ok(None) | Err(_)) | Err(_) => Vec::new(),
            };
            // Fails when the tab has closed.
            let _ = view.update(cx, |view, cx| view.send(Order::Files(files), cx));
        })
        .detach();
    }
}

const fn cursor(pointing: Pointing) -> CursorStyle {
    match pointing {
        Pointing::Default | Pointing::Hidden => CursorStyle::Arrow,
        Pointing::Pointer => CursorStyle::PointingHand,
        Pointing::Text => CursorStyle::IBeam,
        Pointing::Grab => CursorStyle::OpenHand,
        Pointing::Grabbing => CursorStyle::ClosedHand,
        Pointing::NotAllowed => CursorStyle::OperationNotAllowed,
        Pointing::Crosshair => CursorStyle::Crosshair,
        Pointing::ColumnResize => CursorStyle::ResizeLeftRight,
        Pointing::RowResize => CursorStyle::ResizeUpDown,
    }
}
