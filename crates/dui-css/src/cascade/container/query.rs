//! The boolean logic of a container query.

use super::size::container_size_feature;
use dui_core::source_model as m;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum ContainerQueryTokenKind {
    Open,
    Close,
    Word,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct ContainerQueryToken {
    kind: ContainerQueryTokenKind,
    pub(in crate::cascade) start: usize,
    pub(in crate::cascade) end: usize,
}

fn container_query_tokens(text: &str) -> Vec<ContainerQueryToken> {
    let mut tokens = Vec::new();
    let mut word_start = None;
    for (index, character) in text.char_indices() {
        match character {
            '(' | ')' => {
                if let Some(start) = word_start.take() {
                    tokens.push(ContainerQueryToken {
                        kind: ContainerQueryTokenKind::Word,
                        start,
                        end: index,
                    });
                }
                tokens.push(ContainerQueryToken {
                    kind: if character == '(' {
                        ContainerQueryTokenKind::Open
                    } else {
                        ContainerQueryTokenKind::Close
                    },
                    start: index,
                    end: index + character.len_utf8(),
                });
            }
            _ if character.is_whitespace() => {
                if let Some(start) = word_start.take() {
                    tokens.push(ContainerQueryToken {
                        kind: ContainerQueryTokenKind::Word,
                        start,
                        end: index,
                    });
                }
            }
            _ => {
                word_start.get_or_insert(index);
            }
        }
    }
    if let Some(start) = word_start {
        tokens.push(ContainerQueryToken {
            kind: ContainerQueryTokenKind::Word,
            start,
            end: text.len(),
        });
    }
    tokens
}

pub(super) struct ContainerQueryParser<'a> {
    pub(in crate::cascade) text: &'a str,
    pub(in crate::cascade) tokens: Vec<ContainerQueryToken>,
    pub(in crate::cascade) at: usize,
}

impl<'a> ContainerQueryParser<'a> {
    pub(in crate::cascade) fn new(text: &'a str) -> Self {
        Self {
            text,
            tokens: container_query_tokens(text),
            at: 0,
        }
    }

    pub(in crate::cascade) fn token(&self) -> Option<ContainerQueryToken> {
        self.tokens.get(self.at).copied()
    }

    fn word(&self, token: ContainerQueryToken) -> Option<&'a str> {
        (token.kind == ContainerQueryTokenKind::Word).then_some(&self.text[token.start..token.end])
    }

    fn peek_word(&self) -> Option<&'a str> {
        self.token().and_then(|token| self.word(token))
    }

    fn accept_close(&mut self) -> Option<()> {
        (self
            .token()
            .is_some_and(|token| token.kind == ContainerQueryTokenKind::Close))
        .then(|| self.at += 1)
    }

    /// Parse one parenthesized query or leaf. A leaf can itself contain function
    /// parentheses (for example in an unsupported calc value), so leaf fallback consumes
    /// to the matching close instead of splitting on the first close.
    fn parenthesized(&mut self) -> Option<m::BuiltCssContainerLogic> {
        let open = self.token()?;
        if open.kind != ContainerQueryTokenKind::Open {
            return None;
        };
        self.at += 1;
        let content_start = open.end;
        let nested = self.token().is_some_and(|token| {
            token.kind == ContainerQueryTokenKind::Open
                || self.word(token).is_some_and(|word| word == "not")
        });
        if nested {
            let query = self.query()?;
            self.accept_close()?;
            return Some(query);
        }
        let mut depth = 1usize;
        while let Some(token) = self.token() {
            self.at += 1;
            match token.kind {
                ContainerQueryTokenKind::Open => depth += 1,
                ContainerQueryTokenKind::Close => {
                    depth -= 1;
                    if depth == 0 {
                        return Some(container_logic_leaf(
                            self.text[content_start..token.start].trim(),
                        ));
                    }
                }
                ContainerQueryTokenKind::Word => {}
            }
        }
        None
    }

    /// CSS Containment 3 §4.4 query logic. `and` and `or` cannot mix at one
    /// unparenthesized level; `not` applies to one parenthesized query.
    pub(in crate::cascade) fn query(&mut self) -> Option<m::BuiltCssContainerLogic> {
        if self.peek_word() == Some("not") {
            self.at += 1;
            return Some(m::BuiltCssContainerLogic::Not {
                query: Box::new(self.parenthesized()?),
            });
        }
        let first = self.parenthesized()?;
        let mut queries = vec![first];
        let mut operator = None;
        while let Some(word) = self.peek_word() {
            if !matches!(word, "and" | "or") {
                break;
            }
            if operator.is_some_and(|current| current != word) {
                return None;
            }
            operator = Some(word);
            self.at += 1;
            queries.push(self.parenthesized()?);
        }
        if queries.len() == 1 {
            return queries.pop();
        }
        match operator {
            Some("and") => Some(m::BuiltCssContainerLogic::And { queries }),
            Some("or") => Some(m::BuiltCssContainerLogic::Or { queries }),
            _ => None,
        }
    }

    pub(in crate::cascade) fn parse(mut self) -> Option<m::BuiltCssContainerLogic> {
        let query = self.query()?;
        (self.at == self.tokens.len()).then_some(query)
    }
}

fn container_logic_leaf(inner: &str) -> m::BuiltCssContainerLogic {
    if inner.starts_with("style(") || inner.starts_with("style (") {
        return m::BuiltCssContainerLogic::Unsupported {
            reason: format!("container-feature:style:({inner})"),
        };
    }
    let mut min_width = None;
    let mut max_width = None;
    let mut inline_size = false;
    if container_size_feature(inner, &mut min_width, &mut max_width, &mut inline_size) {
        let (min_width, min_width_exclusive) = min_width
            .map(|(length, exclusive)| (Some(length), exclusive))
            .unwrap_or((None, false));
        let (max_width, max_width_exclusive) = max_width
            .map(|(length, exclusive)| (Some(length), exclusive))
            .unwrap_or((None, false));
        m::BuiltCssContainerLogic::Width {
            min_width,
            min_width_exclusive,
            max_width,
            max_width_exclusive,
            inline_size,
        }
    } else {
        m::BuiltCssContainerLogic::Unsupported {
            reason: format!("container-feature:{inner}"),
        }
    }
}

pub(super) fn collect_container_logic_unsupported(
    logic: &m::BuiltCssContainerLogic,
    unsupported: &mut Vec<String>,
) {
    match logic {
        m::BuiltCssContainerLogic::Width { .. } => {}
        m::BuiltCssContainerLogic::Unsupported { reason } => unsupported.push(reason.clone()),
        m::BuiltCssContainerLogic::Not { query } => {
            collect_container_logic_unsupported(query, unsupported);
        }
        m::BuiltCssContainerLogic::And { queries } | m::BuiltCssContainerLogic::Or { queries } => {
            for query in queries {
                collect_container_logic_unsupported(query, unsupported);
            }
        }
    }
}
