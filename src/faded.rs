//! What the storage draws with when its background is to be seen through: every box is thinner,
//! the text and the items are as they are.

use mod_api::{DrawContext, GuiClipRefusal, ItemStack};

/// How much of a box's own opacity is left, in hundredths.
const LEFT: u32 = 45;

pub struct Faded<'a, 'b> {
    pub inner: &'a mut (dyn DrawContext + 'b),
}
pub fn faded(argb: u32) -> u32 {
    ((argb >> 24) * LEFT / 100) << 24 | (argb & 0x00FF_FFFF)
}
impl DrawContext for Faded<'_, '_> {
    fn size(&self) -> [f32; 2] {
        self.inner.size()
    }
    fn text_width(&self, text: &str) -> f32 {
        self.inner.text_width(text)
    }
    fn fill(&mut self, rect: [f32; 4], argb: u32) {
        self.inner.fill(rect, faded(argb));
    }
    fn text(&mut self, text: &str, at: [f32; 2], argb: u32, shadow: bool) {
        self.inner.text(text, at, argb, shadow);
    }
    fn gui_draw_item_with(&mut self, stack: &ItemStack, at: [f32; 2], text: Option<&str>) {
        self.inner.gui_draw_item_with(stack, at, text);
    }
    fn push_clip(&mut self, rect: [f32; 4]) -> Result<(), GuiClipRefusal> {
        self.inner.push_clip(rect)
    }
    fn pop_clip(&mut self) -> Result<(), GuiClipRefusal> {
        self.inner.pop_clip()
    }
}