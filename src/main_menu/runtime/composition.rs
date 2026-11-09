//! Original800x600 art plus full-native text composed once per actual visual state.
use alloc::rc::Weak;
use sdl2::{pixels::Color,rect::Rect,render::{Canvas,Texture,TextureCreator,BlendMode},video::{Window,WindowContext}};
use crate::main_menu::{MainMenuModel,MainMenuError,shell::SinglePlayerShellModel};
use super::{runtime_error,shell_runtime::ShellRuntimeState,text::MenuFonts};

/// Exact owned paint dependencies; no raw native-font identity or frame-clock guess.
#[derive(Clone)]
pub(super) struct Key {
    /// Immutable landing/model data, including installation identity.
    model:MainMenuModel,
    /// Exact source screen/setup/options/text selection/scroll state.
    shell:SinglePlayerShellModel,
    /// Rendered button hover states; within-button movement changes no pixels.
    hover:Vec<bool>,
    /// Full physical target, not the fitted800x600 artwork rectangle.
    extent:(u32,u32),
    /// Caller clip can affect final native labels.
    clip:Option<Rect>,
    /// Primitive blending can affect fallback art.
    blend:BlendMode,
    /// Weak font owner generation; dead owners cannot alias a replacement.
    epoch:Option<Weak<()>>,
}
impl Key {
    /// Explicit foreign fonts cannot safely retain pixels without a lifetime owner.
    pub(super) fn capture(canvas:&Canvas<Window>,model:&MainMenuModel,shell:&ShellRuntimeState,point:(i32,i32),fonts:MenuFonts<'_, '_, '_>)->Option<Self> {
        if !fonts.can_retain() {return None;}
        let extent=canvas.output_size().ok()?;
        Some(Self {model:model.clone(),shell:shell.render_model().clone(),hover:shell.render_hover(model,point),extent,clip:canvas.clip_rect(),blend:canvas.blend_mode(),epoch:fonts.cache_epoch()})
    }
    /// Compare all values and a non-ABA immutable font allocation.
    fn same(&self,other:&Self)->bool {
        let fonts=match (self.epoch.as_ref(),other.epoch.as_ref()) {(Some(left),Some(right))=>left.ptr_eq(right),(None,None)=>true,(Some(_),None)|(None,Some(_))=>false};
        fonts && self.model==other.model && self.shell==other.shell && self.hover==other.hover && self.extent==other.extent && self.clip==other.clip && self.blend==other.blend
    }
}
impl PartialEq for Key {
    fn eq(&self,other:&Self)->bool {self.same(other)}
}
impl Eq for Key {}

/// Two renderer-bound surfaces, retained across screens, input and gameplay handoffs.
#[derive(Default)]
pub(super) struct Cache<'texture> {
    /// Original art resolution remains unchanged.
    art:Option<Texture<'texture>>,
    /// Complete physical output, including original high-resolution text.
    native:Option<Texture<'texture>>,
    /// Native allocation dimensions.
    extent:(u32,u32),
    /// Last successful paint dependency snapshot.
    key:Option<Key>,
    /// Preserve original final paint state on warm copies.
    terminal:Option<(Color,BlendMode)>,
    /// Observable successful paints in fileless regressions.
    #[cfg(test)]
    paints:u32,
}
impl<'texture> Cache<'texture> {
    /// Test the actual retained painter, not a separate model-only cache.
    #[cfg(test)]
    pub(super) const fn paint_count(&self)->u32 {self.paints}
    /// Composes native pixels or copies them without rerasterizing text/art.
    pub(super) fn draw(&mut self,canvas:&mut Canvas<Window>,creator:&'texture TextureCreator<WindowContext>,key:Option<Key>,paint:impl FnOnce(&mut Canvas<Window>,&mut Texture<'texture>)->Result<(),MainMenuError>)->Result<(),MainMenuError> {
        let viewport=canvas.viewport();let extent=(viewport.width(),viewport.height());let clip=canvas.clip_rect();let blend=canvas.blend_mode();
        let warm=self.native.is_some() && key.as_ref().zip(self.key.as_ref()).is_some_and(|(next,previous)|next.same(previous));
        if !warm {
            self.key=None;
            if self.art.is_none() {self.art=Some(creator.create_texture_target(creator.default_pixel_format(),800_u32,600_u32).map_err(|error|runtime_error(error.to_string()))?);}
            if self.native.is_none() || self.extent!=extent {
                let mut target=creator.create_texture_target(creator.default_pixel_format(),extent.0,extent.1).map_err(|error|runtime_error(error.to_string()))?;
                target.set_blend_mode(BlendMode::None);self.native=Some(target);self.extent=extent;
            }
            let art=self.art.as_mut().ok_or_else(||runtime_error("missing retained menu art".to_owned()))?;
            let target=self.native.as_mut().ok_or_else(||runtime_error("missing retained native menu".to_owned()))?;
            let mut result=Ok(());let mut terminal=(canvas.draw_color(),blend);
            let switched=canvas.with_texture_canvas(target,|canvas| {
                canvas.set_viewport(None);canvas.set_clip_rect(clip);canvas.set_blend_mode(blend);
                canvas.set_draw_color(Color::RGB(0_u8,0_u8,0_u8));canvas.clear();
                result=paint(canvas,art);terminal=(canvas.draw_color(),canvas.blend_mode());
            }).map_err(|error|runtime_error(error.to_string()));
            canvas.set_viewport(viewport);canvas.set_clip_rect(clip);canvas.set_blend_mode(terminal.1);canvas.set_draw_color(terminal.0);
            switched.and(result)?;
            self.terminal=Some(terminal);self.key=key;
            #[cfg(test)] {self.paints=self.paints.saturating_add(1_u32);}
        }
        let texture=self.native.as_ref().ok_or_else(||runtime_error("missing composed menu pixels".to_owned()))?;
        canvas.copy(texture,None,None).map_err(runtime_error)?;
        if let Some((color,mode))=self.terminal {canvas.set_draw_color(color);canvas.set_blend_mode(mode);}
        Ok(())
    }
}
#[cfg(test)]
mod tests;
