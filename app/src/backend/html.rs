//! Reads the text of a page in a single pass. It never builds the tree of elements, which some
//! pages make on purpose too expensive to build.

use std::{cell::RefCell, mem};

use html5ever::{
    buffer_queue::BufferQueue,
    tendril::StrTendril,
    tokenizer::{
        Tag, TagKind, Token, TokenSink, TokenSinkResult, Tokenizer,
        states::RawKind::{Rawtext, ScriptData},
    },
};

const HIDDEN: [&str; 5] = ["script", "style", "noscript", "svg", "nav"];
const INLINE: [&str; 13] = [
    "a", "abbr", "b", "em", "font", "i", "mark", "small", "span", "strong", "sub", "sup", "u",
];

#[derive(Default)]
pub struct Page {
    /// The visible text, with a line for each block.
    pub text: String,
    pub json_ld: Vec<String>,
}

pub fn read(html: &str) -> Page {
    let input = BufferQueue::default();
    input.push_back(StrTendril::from_slice(html));
    let tokenizer = Tokenizer::new(Reader::default(), Default::default());
    let _ = tokenizer.feed(&input);
    tokenizer.end();
    tokenizer.sink.0.take().page
}

#[derive(Default)]
struct Reader(RefCell<State>);

#[derive(Default)]
struct State {
    page: Page,
    hidden_in: Option<String>,
    json_ld: Option<String>,
}

impl TokenSink for Reader {
    type Handle = ();

    fn process_token(&self, token: Token, _line: u64) -> TokenSinkResult<()> {
        let mut state = self.0.borrow_mut();
        match token {
            Token::CharacterTokens(text) => state.add_text(&text),
            Token::TagToken(tag) => return state.visit(&tag),
            _ => {}
        }
        TokenSinkResult::Continue
    }
}

impl State {
    fn add_text(&mut self, text: &str) {
        if let Some(json) = &mut self.json_ld {
            json.push_str(text);
        } else if self.hidden_in.is_none() {
            self.page.text.push_str(text);
        }
    }

    fn separate(&mut self) {
        if self.hidden_in.is_none() {
            self.page.text.push('\n');
        }
    }

    fn visit(&mut self, tag: &Tag) -> TokenSinkResult<()> {
        let name = &*tag.name;
        if !INLINE.contains(&name) {
            self.separate();
        }
        if tag.kind == TagKind::EndTag {
            if self.hidden_in.as_deref() == Some(name) {
                self.hidden_in = None;
            }
            if name == "script" {
                self.page.json_ld.extend(mem::take(&mut self.json_ld));
            }
            return TokenSinkResult::Continue;
        }

        if HIDDEN.contains(&name) && self.hidden_in.is_none() && !tag.self_closing {
            self.hidden_in = Some(name.to_owned());
        }
        match name {
            "script" => {
                let is_json_ld = |value: &str| value.eq_ignore_ascii_case("application/ld+json");
                let is_json_ld = tag
                    .attrs
                    .iter()
                    .any(|a| &*a.name.local == "type" && is_json_ld(a.value.trim()));
                self.json_ld = is_json_ld.then(String::new);
                TokenSinkResult::RawData(ScriptData)
            }
            "style" => TokenSinkResult::RawData(Rawtext),
            _ => TokenSinkResult::Continue,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn separates_text_and_data() {
        let page = read(
            r#"<style>p > a{}</style><nav>Menú</nav><h1>Flan &amp; <b>na</b>ta</h1>
            <script>"<p>x</p>"</script><script type="application/ld+json">{"a":"<b>"}</script>
            <svg/><p>Huevos"#,
        );
        let words: Vec<&str> = page.text.split_whitespace().collect();
        assert_eq!(words, ["Flan", "&", "nata", "Huevos"]);
        assert_eq!(page.json_ld, [r#"{"a":"<b>"}"#]);
    }
}
