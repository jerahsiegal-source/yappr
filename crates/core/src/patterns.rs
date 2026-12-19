pub const FILLER: &str = r#"(?i)(?<![\w'])(?:u+m+|u+h+|e+r+m+|h+m+|m+h+m+)(?![\w'])[,.]?\s*"#;
pub const REPEAT: &str = r#"(?i)\b(\w+)(?:,?\s+\1\b)+"#;
pub const NEEDS_LLM: &str = r#"(?i)\b(?:u+m+|u+h+|e+r+m*|h+m+|like|you know|i mean|basically|sort of|kind of|so yeah|right|okay so|actually|no|nope|wait|sorry|scratch|strike|never ?mind|rephrase|instead|whatever|first|second|step|number|hyphen|dash|slash|dot|period|comma|colon|quote|question mark|exclamation|new line|new paragraph|bracket)\b|\b(\w+(?: \w+){0,2}),? \1\b|\b[A-Za-z] [A-Za-z]\b"#;
pub const OPENER: &str = r#"(?i)^\W*(?:sure|certainly|of course|absolutely|here(?:'s| is| are)|i can(?:'t| not)|i'm sorry|as an ai|okay, here|great question)\b"#;
pub const LIST_LINE: &str = r#"(?m)^\s*(?:[-*•]|\d+[.)]|\[[ xX]?\])\s+"#;
pub const MARKUP: &str = r#"(?m)^\s*#{1,6}\s|\*\*\w[^*\n]*\*\*|```|\[[ xX]\]|☐|☑"#;
pub const ENUM: &str = r#"(?i)\b(first|second|third|fourth|fifth|step (?:one|two|three|[1-5])|number (?:one|two|three|[1-5]))(?:ly)?\b"#;
pub const REQUEST: &str = r#"(?i)^(?:okay,? |so,? |and |please,? |can you |could you |would you )*(?:put|turn|make|write|summari[sz]e|translate|create|list|convert|rewrite|format|reply|respond|give|draft|explain|answer|shorten|expand|fix|ignore)\b"#;
pub const CORRECTION: &str = r#"(?i)\b(?:no|wait|scratch|strike|never ?mind|actually|instead|forget|rephrase|i mean|sorry|start over|ignore that)\b"#;
pub const WORD: &str = r#"[^\W_][\w']*"#;
pub const TOKEN: &str = r#"[\w][\w'’.@+-]*[\w]|[\w]"#;
pub const EMAIL: &str =
    r#"[A-Za-z0-9][A-Za-z0-9._%+-]*@[A-Za-z0-9-]+(?:\.[A-Za-z0-9-]+)*\.[A-Za-z]{2,}"#;
pub const NAME: &str = r#"[A-Za-z][A-Za-z'’-]*[A-Za-z]"#;
pub const STOP:&str="a about all also an and any are as at be been but by can could did do does don't for from had has have he here how i i'll i'm i've if in into is it it's its just let's me more most my no not of okay on only or other our out over really she should so some such than that that's the their them then there these they this those to too up us very was we we're were what when where which who why will with would yes you you're your";
pub const COMMON:&str="a about above accept affect after again against all allowed almost alone along aloud already also although always am among an and another any anyone anything are around as ask at ate away back bare be bear became because become been before began behind being below best better between big both brake break bring but buy by bye call came can cannot car case cell change cite city come complement compliment could country course cut day dear deer did die different do does doing don't done down during dye each early easy effect eight end enough even ever every except eye face fact fair family far fare feel few find fine first five flour flower for fore form four free friend from full gave get give go going gone good got great group had hand hard has have he head hear heard help her here hers herself high him himself his hold hole home hour house how however i if important in into is it it's its itself just keep kind knew knot know known large last late later lead least leave led left less let life light like line little live long look loose lose lot made maid mail make male man many may maybe me mean meat meet men might mind more morning most move much must my myself name near need never new next nice night nine no none nor not nothing now number of off often old on once one only open or other our ours out over own pair part passed past peace pear people piece place plain plan plane play point principal principle put quite rain rather read real really reign rein right rite road rode role roll room run said sail sale same saw say scene sea see seem seen sell send set seven several sew she should show side sight since site six small so some someone something sometimes son soon sound sow stair stare start stationary stationery steal steel still stop such sum sun sure tail take tale talk tell ten than thank thanks that that's the their theirs them themselves then there there's these they they're thing things think third this those though thought three threw through time to today together told too took toward town tried true try turn two under until up upon us use used very waist wait want was waste way we we're weak wear weather week weight well went were what when where whether which while who who's whole whom whose why will witch with within without won wood word words work world would write wrong year yes yet you you're your yours yourself";
pub const NAME_WORDS:&str="amber april art august bill bob buck bud carol chase cliff cole dale dawn dean don drew earl faith frank gene glen grant guy harry heath hope hunter ivy jack jean jerry joy june lane lily mark max may nick norm page pat penny ray reed rich rob rose ruby rusty sage sandy skip sky sue summer victor wade ward will";
pub const NO_DEDUP: &str = "bye do go ha had is no really so that very";
pub fn letter(t: &str) -> &str {
    match t {
        "ay" => "a",
        "bee" => "b",
        "be" => "b",
        "see" => "c",
        "sea" => "c",
        "dee" => "d",
        "gee" => "g",
        "jay" => "j",
        "kay" => "k",
        "el" => "l",
        "em" => "m",
        "en" => "n",
        "oh" => "o",
        "pee" => "p",
        "cue" => "q",
        "queue" => "q",
        "are" => "r",
        "ess" => "s",
        "es" => "s",
        "tee" => "t",
        "tea" => "t",
        "vee" => "v",
        "ex" => "x",
        "why" => "y",
        "zee" => "z",
        "zed" => "z",
        _ => t,
    }
}
