//! Kite and the party members in a fight: Kite's `ccPlayer` ([`kite`]) and
//! the riding Grunty ([`ride`]); a member's `ccFellow` frame ([`fellow`]),
//! its `ccAI` decisions ([`ai`]) and chat lines ([`chat`]); the check of
//! every move against bodies and walls ([`collide`]); the movement
//! the AI asks for ([`ai_move`], [`follow`], [`navi`]), carried out
//! through one runtime ([`motion`]); the party's bookkeeping task
//! `ccThSpc` ([`frame`]); and, not the game's, a member under the pad in
//! Kite's place ([`lead`]).

pub mod ai;
pub mod ai_move;
pub mod chat;
pub mod collide;
pub mod fellow;
pub mod follow;
pub mod frame;
pub mod kite;
pub mod lead;
pub mod motion;
pub mod navi;
pub mod ride;
