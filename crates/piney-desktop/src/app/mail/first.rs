//! The reply window as Japan's first volume has it (INFJ desktop.prg
//! `SubReplyMail` 0x003eb2a0, `ResWindow_Control` 0x003eb4f0, `PreviewRes`
//! 0x003ebfc0), before the pages were taken down a frame late: leaving a
//! reply's page and leaving the chooser are the same press, so both sound,
//! and the page still draws, from its top, as it is left. Leaving while the
//! confirmation opens keeps the page's text: the next reply shows its own
//! title over the last one's body.

use super::*;

impl Mailer {
    /// `ResWindow_Control(mail)`: -1 while running.
    pub(super) fn first_res_window_control(&mut self, x: &mut MailCtx, k: Keys, m: usize) -> i32 {
        let (ok, cancel) = (k.push & k.ok != 0, k.push & k.cancel != 0);
        let chosen = self.chosen(m);
        match self.res_mode {
            8 | 10 => {
                if self.res_mode == 8 {
                    self.open_replies();
                }
                if self.fade_in() {
                    self.res_mode = 9;
                }
                self.set_a(self.alpha);
                self.res_window(x, Some(RELAYSIZE), 0);
                self.reply_list(x, m);
            }
            9 => {
                if std::mem::take(&mut self.resw_rdel) {
                    self.first_preview_res(x, k, m, chosen.as_ref(), -1);
                }
                self.choose_reply(x, k);
                if self.lock > 0 && ok {
                    self.rep.push_flg = 0;
                    self.rep.push_cnt = 0;
                    x.req.push(Request::Se(Se::OPEN));
                    if self.res_no != 2 {
                        self.set_res_phot();
                        self.res_mode = 13;
                        return self.res_no;
                    }
                    self.res_mode = 15;
                    self.lock = 1;
                    self.set_phot();
                    return 4;
                }
                self.res_window(x, Some(RELAYSIZE), 0);
                self.reply_list(x, m);
            }
            13 => {
                if cancel {
                    self.res_mode = 9;
                    x.req.push(Request::Se(Se::CLOSE));
                    self.resw_rdel = true;
                }
                if ok {
                    x.req.push(Request::Se(Se::OPEN));
                    self.res_mode = 11;
                    self.alpha = 0;
                }
                self.first_preview_res(x, k, m, chosen.as_ref(), -1);
            }
            11 => {
                if self.fade_in() {
                    self.res_mode = 14;
                }
                self.set_a(self.alpha);
                self.res_window(x, None, 0);
                self.check_list(x);
                self.first_preview_res(x, k, m, chosen.as_ref(), -1);
            }
            14 => {
                self.choose_yes_no(x, k);
                if ok {
                    x.req.push(Request::Se(Se::OPEN));
                    self.first_preview_res(x, k, m, chosen.as_ref(), self.check_no);
                    if self.check_no == 0 {
                        self.res_mode = 13;
                        return 1;
                    }
                    self.answered(x, m);
                    self.alpha = 0;
                    self.res_mode = 15;
                    self.resw_del = true;
                } else {
                    self.first_preview_res(x, k, m, chosen.as_ref(), -1);
                }
                if cancel {
                    x.req.push(Request::Se(Se::CLOSE));
                    self.res_mode = 13;
                    return 1;
                }
                if self.res_mode != 15 {
                    self.res_window(x, None, 0);
                    self.check_list(x);
                }
            }
            15 => return self.close_replies(),
            _ => {}
        }
        if self.lock > 0 && cancel {
            x.req.push(Request::Se(Se::CLOSE));
            self.alpha = 0;
            self.res_mode = 10;
            self.lock = 1;
            self.set_phot();
            return 2;
        }
        if k.unpush & (k.ok | k.cancel) != 0 {
            self.lock = 2;
        }
        -1
    }

    /// `PreviewRes(re, arg)`: the chosen reply's text.
    fn first_preview_res(&mut self, x: &mut MailCtx, k: Keys, m: usize, re: Option<&ReMail>, arg: i32) {
        let Some(re) = re else { return };
        let (ok, cancel) = (k.push & k.ok != 0, k.push & k.cancel != 0);
        let line = re.lines.len() as i32;
        match self.pre_res_mode {
            16 | 17 => {
                if self.pre_res_mode == 16 {
                    self.res_text = Some((m, self.res_no));
                    self.pre_res_mode = 17;
                }
                self.move_body(x, k, Scroll::PreRes, line);
                self.set_length_body(x, self.pre_res_pos, self.pre_res_pos, line);
                if ok {
                    self.pre_res_mode = 18;
                }
                if cancel {
                    self.pre_res_pos = 0;
                    self.pre_res_mode = 19;
                }
                self.first_write_res(x, re);
            }
            18 => {
                if cancel {
                    self.pre_res_mode = 17;
                }
                if ok {
                    match arg {
                        0 => self.pre_res_mode = 17,
                        1 => self.pre_res_mode = 19,
                        _ => {}
                    }
                }
                if arg <= 0 {
                    self.first_write_res(x, re);
                    self.set_length_body(x, self.pre_res_pos, 0, line);
                }
            }
            _ => {
                self.res_text = None;
                self.pre_res_mode = 16;
            }
        }
    }

    /// The page: reply `re`'s title, sender and length around the body and
    /// the kanji that `SetMailData` last made.
    fn first_write_res(&mut self, x: &mut MailCtx, re: &ReMail) {
        let made = self.res_text.and_then(|(m, n)| self.reply(m, n)).unwrap_or_else(|| re.clone());
        let view = x.views.kanji;
        let at = Places::of(x.fonts.region());
        let rows = made.lines.iter().take(re.lines.len());
        for (r, l) in rows.skip(self.pre_res_pos.max(0) as usize).take(ROWS as usize).enumerate() {
            x.text(KANJI_LAYER, &view, at.from_x, (at.row_y + ROW_H * r as i32) as f32, l, true);
        }
        // Its last two kanji are the head's; a longer body's are plain.
        for (i, dx, s) in [(0, at.title_x, &re.title), (1, at.from_x, &re.from)] {
            if re.lines.len() + i >= made.lines.len() {
                x.head(&view, dx, 22.0, s);
            } else {
                x.text(KANJI_LAYER, &view, dx, 22.0, s, true);
            }
        }
    }
}
