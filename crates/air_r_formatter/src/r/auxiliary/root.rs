use air_r_syntax::RRoot;
use air_r_syntax::RRootFields;
use biome_formatter::CstFormatContext;
use biome_formatter::write;

use crate::comments_ext::CommentsExt;
use crate::joiner_ext::EmptyLines;
use crate::prelude::*;
use crate::r::lists::statement_list::FormatRStatementListOptions;

#[derive(Debug, Clone, Default)]
pub(crate) struct FormatRRoot;

impl FormatNodeRule<RRoot> for FormatRRoot {
    fn fmt_fields(&self, node: &RRoot, f: &mut RFormatter) -> FormatResult<()> {
        let RRootFields {
            bom_token,
            statements,
            eof_token,
        } = node.as_fields();

        let options = FormatRStatementListOptions {
            empty_lines: EmptyLines::Double,
        };

        write!(
            f,
            [
                bom_token.format(),
                statements.format().with_options(options),
                hard_line_break(),
                format_removed(&eof_token?),
            ]
        )
    }

    fn is_suppressed(&self, node: &RRoot, f: &RFormatter) -> bool {
        let comments = f.context().comments();
        comments.mark_suppression_checked(node.syntax());

        comments.has_skip_file_directive(node)
    }
}
