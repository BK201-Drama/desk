//! Paint session: plugins draw through this, not through Board methods.
#![cfg(windows)]

use super::*;
use crate::plugin::Slot;

#[derive(Clone, Copy)]
pub struct SlotGeom {
    pub slot: Slot,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub left_w: i32,
    pub css_w: i32,
    pub css_h: i32,
}

pub struct PaintCtx<'a> {
    pub board: &'a mut Board,
    pub frame: &'a mut Frame,
    pub data: &'a Live,
}

impl Board {
    pub(crate) fn paint_ctx<'a>(
        &'a mut self,
        frame: &'a mut Frame,
        data: &'a Live,
    ) -> PaintCtx<'a> {
        PaintCtx {
            board: self,
            frame,
            data,
        }
    }
}
