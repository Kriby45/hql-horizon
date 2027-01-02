//! What a block of the HUD draws with when the player sized it: it lays itself out at its own
//! size, and everything is made larger or smaller about its top left.

use mod_api::{DrawContext, ItemStack};

pub struct Scaled<'a, 'b> {
    pub inner: &'a mut (dyn DrawContext + 'b),
    pub origin: [f32; 2],
    pub scale: f32,
}
impl Scaled<'_, '_> {
    fn at(&self, p: [f32; 2]) -> [f32; 2] {
        std::array::from_fn(|n| self.origin[n] + (p[n] - self.origin[n]) * self.scale)
    }
}
impl DrawContext for Scaled<'_, '_> {
    /// The screen as the block sees it.
    fn size(&self) -> [f32; 2] {
        let size = self.inner.size();
        std::array::from_fn(|n| self.origin[n] + (size[n] - self.origin[n]) / self.scale)
    }
    fn text_width(&self, text: &str) -> f32 {
        self.inner.text_width(text)
    }
    fn fill(&mut self, [x, y, w, h]: [f32; 4], argb: u32) {
        let [left, top] = self.at([x, y]);
        self.inner.fill([left, top, w * self.scale, h * self.scale], argb);
    }
    fn text(&mut self, text: &str, at: [f32; 2], argb: u32, shadow: bool) {
        let at = self.at(at);
        if self.scale == 1.0 {
            self.inner.text(text, at, argb, shadow);
        } else {
            self.inner.text_scaled(text, at, argb, shadow, self.scale);
        }
    }
    fn text_scaled(&mut self, text: &str, at: [f32; 2], argb: u32, shadow: bool, scale: f32) {
        let at = self.at(at);
        self.inner.text_scaled(text, at, argb, shadow, scale * self.scale);
    }
    fn item_stack(&mut self, stack: &ItemStack, at: [f32; 2], size: f32) -> bool {
        let at = self.at(at);
        self.inner.item_stack(stack, at, size * self.scale)
    }
    fn gui_draw_item_with(&mut self, stack: &ItemStack, at: [f32; 2], text: Option<&str>) {
        if self.scale == 1.0 {
            let at = self.at(at);
            return self.inner.gui_draw_item_with(stack, at, text);
        }
        // The game's own slot can't be sized: the icon, then how many there are.
        self.item_stack(stack, at, 16.0);
        let count = text.map(str::to_owned).or_else(|| (stack.count() > 1).then(|| stack.count().to_string()));
        if let Some(count) = count {
            let left = at[0] + 17.0 - self.text_width(&count);
            self.text(&count, [left, at[1] + 9.0], 0xFFFF_FFFF, true);
        }
    }
}