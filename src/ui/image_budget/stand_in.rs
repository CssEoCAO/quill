//! A smaller picture shown in a larger one's place while that decodes.
#![deny(clippy::indexing_slicing)]

use gpui_kit::{App, ImageSource, Window};
use std::sync::Arc;

/// `sharp`, or `small` until it is decoded. The two are different files
/// (a photo's sizes), so the cache can't stand one in for the other by
/// itself as it does for two decodes of one file.
pub(in crate::ui) fn with_stand_in(sharp: ImageSource, small: ImageSource) -> ImageSource {
    let (ImageSource::Custom(sharp), ImageSource::Custom(small)) = (&sharp, &small) else {
        return sharp;
    };
    let (sharp, small) = (sharp.clone(), small.clone());
    ImageSource::Custom(Arc::new(move |window: &mut Window, cx: &mut App| {
        sharp(window, cx).or_else(|| small(window, cx).filter(Result::is_ok))
    }))
}
