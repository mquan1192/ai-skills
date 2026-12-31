//! Names of table rows that do not simply add up to the total below them. Read by H19 of `q design report-check` and
//! DS11 of `q review doc-scan`; match them against the NFKC text of each cell of a row.

use crate::re::flags::I;
use crate::re_static;

// a part of the row above, or the opening value of a table of ins and outs: such a table is not read
re_static!(pub NO_SUM, r"^[-–•+*・\s(]*(?:trong\s+(?:số\s+)?đó|bao\s+gồm|of\s+which|thereof|including|incl\.|うち|内訳|内数)|đầu\s+kỳ|(?:tồn|dư)\s+(?:kho\s+)?đầu|^opening$|(?:opening|beginning)\s+(?:balance|stock|inventory)|brought\s+forward|期首|月初|前[年期月]残|繰越|繰り越し", I);
// a discount is often written without a minus sign: it is taken off, or it is a remark only
re_static!(pub DISCOUNT, r"giảm\s+(?:giá|trừ)|chiết\s+khấu|khấu\s+trừ|discount|rebate|refund|deduction|値引|割引|返金|返品|控除", I);

#[cfg(test)]
mod tests {
    #[test]
    fn patterns_compile() {
        assert_eq!(crate::re::force_all(&[&super::NO_SUM, &super::DISCOUNT]), Vec::<String>::new());
    }
}
