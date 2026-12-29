use syrup_graphics::Shader;

use super::visuals::{Read, refill};
use crate::{Component, Context, Event, Paint};

type Draw = dyn FnMut(&mut Paint<'_>);

/// Fills its area with a [`Shader`].
///
/// Without a graphics card it draws the fallback. The same happens when the program has a mistake,
/// which the log then explains.
pub struct ShaderView {
    shader: Shader,
    read: Option<Read>,
    data: Vec<f32>,
    fallback: Option<Box<Draw>>,
    seconds: f64,
    is_still: bool,
    has_failed: bool,
}

impl std::fmt::Debug for ShaderView {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("ShaderView")
            .field("shader", &self.shader)
            .field("seconds", &self.seconds)
            .finish_non_exhaustive()
    }
}

impl ShaderView {
    pub fn new(shader: Shader) -> Self {
        Self {
            shader,
            read: None,
            data: Vec::new(),
            fallback: None,
            seconds: 0.0,
            is_still: false,
            has_failed: false,
        }
    }

    /// Appends the numbers that the shader finds in `data`, for each picture.
    pub fn data(mut self, read: impl FnMut(&mut Vec<f32>) + 'static) -> Self {
        self.read = Some(Box::new(read));
        self
    }

    /// Draws when no graphics card can.
    pub fn fallback(mut self, draw: impl FnMut(&mut Paint<'_>) + 'static) -> Self {
        self.fallback = Some(Box::new(draw));
        self
    }

    /// Draws again only when the data changes. The time stands still.
    pub fn still(mut self) -> Self {
        self.is_still = true;
        self
    }
}

impl Component for ShaderView {
    fn attached(&mut self, context: &mut Context<'_>) {
        if let Some(read) = &mut self.read {
            refill(read, &mut self.data);
        }
        context.set_animated(true);
    }

    fn paint(&mut self, paint: &mut Paint<'_>) {
        let (area, time) = (paint.bounds(), self.seconds as f32);
        let result = self.shader.draw(paint.graphics, area, time, &self.data);
        if let Err(error) = &result
            && !std::mem::replace(&mut self.has_failed, true)
        {
            tracing::error!("{error}");
        }
        if !matches!(result, Ok(true))
            && let Some(fallback) = &mut self.fallback
        {
            fallback(paint);
        }
    }

    fn event(&mut self, event: &Event, context: &mut Context<'_>) -> bool {
        if let Event::Frame(elapsed) = event {
            let read = self.read.as_mut();
            let has_changed = read.is_some_and(|read| refill(read, &mut self.data));
            if !self.is_still {
                self.seconds += elapsed.as_secs_f64();
            }
            if has_changed || !self.is_still {
                context.repaint();
            }
        }
        false
    }
}
