use toolbox_plan::ParametersChange;

use crate::SummaryCode;
use crate::domain::Summary;

/// The words of one boot loader for a change of the kernel parameters.
pub(super) struct ParameterCodes {
    pub add: SummaryCode,
    pub remove: SummaryCode,
    pub change: SummaryCode,
}

impl ParameterCodes {
    pub fn summary(&self, change: &ParametersChange) -> Summary {
        let ParametersChange { add, remove } = change;

        if remove.is_empty() {
            Summary::of(self.add, add.to_string())
        } else if add.is_empty() {
            Summary::of(self.remove, remove.to_string())
        } else {
            Summary::pair(self.change, add.to_string(), remove.to_string())
        }
    }
}
