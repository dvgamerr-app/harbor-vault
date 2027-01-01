//! Website icons in the item list, loaded in the background and kept in memory.
use super::*;
use gpui::{Image, ImageFormat, ImageSource, img};
use harbor_vault::website_icons;
use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    sync::Arc,
};

const PARALLEL: usize = 6;

#[derive(Default)]
pub(super) struct WebsiteIcons {
    /// By service and host; `None` while loading and when there is no icon.
    icons: HashMap<(String, String), Option<Arc<Image>>>,
    wanted: RefCell<HashSet<(String, String)>>,
    /// Not loaded because of an error; the next sync tries them again.
    failed: Vec<(String, String)>,
    loading: usize,
}

impl WebsiteIcons {
    /// Drops the icons and website names of a vault that closes. Running downloads still count.
    pub(super) fn forget(&mut self, cx: &mut App) {
        for (_, icon) in self.icons.drain() {
            if let Some(icon) = icon {
                ImageSource::Image(icon).remove_asset(cx);
            }
        }
        self.wanted.get_mut().clear();
        self.failed.clear();
    }

    pub(super) fn retry_failed(&mut self) {
        for key in self.failed.drain(..) {
            self.icons.remove(&key);
        }
    }
}

fn decode(bytes: Vec<u8>) -> Option<Arc<Image>> {
    let format = match bytes.as_slice() {
        [0x89, b'P', b'N', b'G', ..] => ImageFormat::Png,
        [0xff, 0xd8, 0xff, ..] => ImageFormat::Jpeg,
        [b'G', b'I', b'F', b'8', ..] => ImageFormat::Gif,
        [
            b'R',
            b'I',
            b'F',
            b'F',
            _,
            _,
            _,
            _,
            b'W',
            b'E',
            b'B',
            b'P',
            ..,
        ] => ImageFormat::Webp,
        _ => return None,
    };
    Some(Arc::new(Image::from_bytes(format, bytes)))
}

impl VaultUi {
    fn website_icon(&self, item: &Item) -> Option<Arc<Image>> {
        if item.kind != Kind::Login || !self.remote || !self.appearance.preferences.website_icons {
            return None;
        }
        let Ok(ActiveAccount::Saved(account)) = self.backend.as_ref()?.active_account() else {
            return None;
        };
        let key = (
            website_icons::service(&account.address),
            website_icons::host(&item.uri)?,
        );
        match self.website_icons.icons.get(&key) {
            Some(icon) => icon.clone(),
            None => {
                self.website_icons.wanted.borrow_mut().insert(key);
                None
            }
        }
    }

    /// The website's icon, or the icon of the item's kind.
    pub(super) fn item_tile(&self, item: &Item, highlighted: bool) -> gpui::Div {
        let Some(icon) = self.website_icon(item) else {
            return item_form_ui::icon_tile(item_form_ui::kind_icon(item.kind))
                .when(highlighted, |tile| tile.bg(surface()));
        };
        div()
            .size(px(design::CONTROL_HEIGHT))
            .flex_none()
            .rounded(px(design::CONTROL_RADIUS))
            // Many icons are dark on transparent.
            .bg(gpui::white())
            .border_1()
            .border_color(rgb(LINE))
            .flex()
            .items_center()
            .justify_center()
            .child(img(ImageSource::Image(icon)).size(px(24.)))
    }

    pub(super) fn poll_website_icons(&mut self, cx: &mut Context<Self>) {
        while self.website_icons.loading < PARALLEL {
            let next = self.website_icons.wanted.borrow().iter().next().cloned();
            let Some(key) = next else {
                return;
            };
            self.website_icons.wanted.borrow_mut().remove(&key);
            if self.website_icons.icons.insert(key.clone(), None).is_some() {
                continue;
            }
            self.website_icons.loading += 1;
            let (service, host) = key.clone();
            let work = cx
                .background_executor()
                .spawn(async move { website_icons::load(&service, &host) });
            cx.spawn(async move |view, cx| {
                let loaded = work.await;
                let _ = view.update(cx, |this, cx| {
                    this.website_icons.loading -= 1;
                    let Some(icon) = this.website_icons.icons.get_mut(&key) else {
                        // The vault closed meanwhile.
                        return;
                    };
                    match loaded {
                        Ok(bytes) => {
                            *icon = bytes.and_then(decode);
                            cx.notify();
                        }
                        // The list keeps the icon of the item's kind.
                        Err(error) => {
                            diagnostics::record(Level::Error, "icon", &format!("{error:#}"));
                            this.website_icons.failed.push(key);
                        }
                    }
                });
            })
            .detach();
        }
    }
}
