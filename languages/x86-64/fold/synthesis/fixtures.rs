// Closed inventory. Only checked-in static functions appear here.
// Each reviewed source generates both the linked text and its comparison bytes.
macro_rules! item {
    ($m:ident,$s:ident,$t:ident,$w:ident,$u:ident,$ps:literal,$ls:literal,$pw:literal,$lw:literal,$map:literal) => {
        mod $m {
            include!("../static_leaf.rs");
            const SEEDS:&[u8]=include_bytes!($map).split_at(6).1;
            static_leaf!(sysv,$s,$t,"sysv64",$ps,$ls,SEEDS);
            static_leaf!(windows,$w,$u,"win64",$pw,$lw,SEEDS);
            pub(super) fn linked(windows:bool)->super::Link{
                if windows{(windows::image().unwrap(),windows::call)}
                else{(sysv::image().unwrap(),sysv::call)}
            }
        }
    }
}
item!(leaf0,syn0_sysv,SYN0_SYSV_DATA,syn0_win,SYN0_WIN_DATA,"programs/ansi-sequences/sysv.bin",123,"programs/ansi-sequences/windows.bin",121,"programs/ansi-sequences/sysv.sf01");
item!(leaf1,syn1_sysv,SYN1_SYSV_DATA,syn1_win,SYN1_WIN_DATA,"programs/base64-groups/sysv.bin",193,"programs/base64-groups/windows.bin",191,"programs/base64-groups/sysv.sf01");
item!(leaf2,syn2_sysv,SYN2_SYSV_DATA,syn2_win,SYN2_WIN_DATA,"programs/blank-lines/sysv.bin",143,"programs/blank-lines/windows.bin",141,"programs/blank-lines/sysv.sf01");
item!(leaf3,syn3_sysv,SYN3_SYSV_DATA,syn3_win,SYN3_WIN_DATA,"programs/blocks/sysv.bin",135,"programs/blocks/windows.bin",133,"programs/blocks/sysv.sf01");
item!(leaf4,syn4_sysv,SYN4_SYSV_DATA,syn4_win,SYN4_WIN_DATA,"programs/c-strings/sysv.bin",163,"programs/c-strings/windows.bin",161,"programs/c-strings/sysv.sf01");
item!(leaf5,syn5_sysv,SYN5_SYSV_DATA,syn5_win,SYN5_WIN_DATA,"programs/csv-records/sysv.bin",114,"programs/csv-records/windows.bin",112,"programs/csv-records/sysv.sf01");
item!(leaf6,syn6_sysv,SYN6_SYSV_DATA,syn6_win,SYN6_WIN_DATA,"programs/frames/sysv.bin",174,"programs/frames/windows.bin",172,"programs/frames/sysv.sf01");
item!(leaf7,syn7_sysv,SYN7_SYSV_DATA,syn7_win,SYN7_WIN_DATA,"programs/hex-prefix/sysv.bin",151,"programs/hex-prefix/windows.bin",149,"programs/hex-prefix/sysv.sf01");
item!(leaf8,syn8_sysv,SYN8_SYSV_DATA,syn8_win,SYN8_WIN_DATA,"programs/interlock/sysv.bin",150,"programs/interlock/windows.bin",148,"programs/interlock/sysv.sf01");
item!(leaf9,syn9_sysv,SYN9_SYSV_DATA,syn9_win,SYN9_WIN_DATA,"programs/line-comments/sysv.bin",160,"programs/line-comments/windows.bin",158,"programs/line-comments/sysv.sf01");
item!(leaf10,syn10_sysv,SYN10_SYSV_DATA,syn10_win,SYN10_WIN_DATA,"programs/mbox/sysv.bin",223,"programs/mbox/windows.bin",221,"programs/mbox/sysv.sf01");
item!(leaf11,syn11_sysv,SYN11_SYSV_DATA,syn11_win,SYN11_WIN_DATA,"programs/members/sysv.bin",169,"programs/members/windows.bin",167,"programs/members/sysv.sf01");
item!(leaf12,syn12_sysv,SYN12_SYSV_DATA,syn12_win,SYN12_WIN_DATA,"programs/null-words/sysv.bin",134,"programs/null-words/windows.bin",132,"programs/null-words/sysv.sf01");
item!(leaf13,syn13_sysv,SYN13_SYSV_DATA,syn13_win,SYN13_WIN_DATA,"programs/numbers/sysv.bin",110,"programs/numbers/windows.bin",108,"programs/numbers/sysv.sf01");
item!(leaf14,syn14_sysv,SYN14_SYSV_DATA,syn14_win,SYN14_WIN_DATA,"programs/percent-codes/sysv.bin",173,"programs/percent-codes/windows.bin",171,"programs/percent-codes/sysv.sf01");
item!(leaf15,syn15_sysv,SYN15_SYSV_DATA,syn15_win,SYN15_WIN_DATA,"programs/slip-packets/sysv.bin",63,"programs/slip-packets/windows.bin",61,"programs/slip-packets/sysv.sf01");
item!(leaf16,syn16_sysv,SYN16_SYSV_DATA,syn16_win,SYN16_WIN_DATA,"programs/words/sysv.bin",128,"programs/words/windows.bin",126,"programs/words/sysv.sf01");
item!(leaf17,syn17_sysv,SYN17_SYSV_DATA,syn17_win,SYN17_WIN_DATA,"../applications/blocks/sysv.bin",153,"../applications/blocks/windows.bin",148,"../applications/blocks/sysv.sf01");
item!(leaf18,syn18_sysv,SYN18_SYSV_DATA,syn18_win,SYN18_WIN_DATA,"../applications/blocks/specialization/sysv.bin",126,"../applications/blocks/specialization/windows.bin",121,"../applications/blocks/specialization/sysv.sf01");
item!(leaf19,syn19_sysv,SYN19_SYSV_DATA,syn19_win,SYN19_WIN_DATA,"../applications/frames/sysv.bin",168,"../applications/frames/windows.bin",166,"../applications/frames/sysv.sf01");
item!(leaf20,syn20_sysv,SYN20_SYSV_DATA,syn20_win,SYN20_WIN_DATA,"../applications/mbox/sysv.bin",230,"../applications/mbox/windows.bin",228,"../applications/mbox/sysv.sf01");
item!(leaf21,syn21_sysv,SYN21_SYSV_DATA,syn21_win,SYN21_WIN_DATA,"../applications/members/sysv.bin",129,"../applications/members/windows.bin",127,"../applications/members/sysv.sf01");

fn registry()->[Entry;22]{
    [
        Entry{task:"ansi-sequences",version:"search",profile:Profile::Er01,link:leaf0::linked,table:include_bytes!("programs/ansi-sequences/policy.ft01"),maps:[include_bytes!("programs/ansi-sequences/sysv.sf01"),include_bytes!("programs/ansi-sequences/windows.sf01")]},
        Entry{task:"base64-groups",version:"search",profile:Profile::Er01,link:leaf1::linked,table:include_bytes!("programs/base64-groups/policy.ft01"),maps:[include_bytes!("programs/base64-groups/sysv.sf01"),include_bytes!("programs/base64-groups/windows.sf01")]},
        Entry{task:"blank-lines",version:"search",profile:Profile::Er01,link:leaf2::linked,table:include_bytes!("programs/blank-lines/policy.ft01"),maps:[include_bytes!("programs/blank-lines/sysv.sf01"),include_bytes!("programs/blank-lines/windows.sf01")]},
        Entry{task:"blocks",version:"search",profile:Profile::Er01,link:leaf3::linked,table:include_bytes!("../applications/blocks/blocks.ft01"),maps:[include_bytes!("programs/blocks/sysv.sf01"),include_bytes!("programs/blocks/windows.sf01")]},
        Entry{task:"c-strings",version:"search",profile:Profile::Er01,link:leaf4::linked,table:include_bytes!("programs/c-strings/policy.ft01"),maps:[include_bytes!("programs/c-strings/sysv.sf01"),include_bytes!("programs/c-strings/windows.sf01")]},
        Entry{task:"csv-records",version:"search",profile:Profile::Er01,link:leaf5::linked,table:include_bytes!("programs/csv-records/policy.ft01"),maps:[include_bytes!("programs/csv-records/sysv.sf01"),include_bytes!("programs/csv-records/windows.sf01")]},
        Entry{task:"frames",version:"search",profile:Profile::Er01,link:leaf6::linked,table:include_bytes!("../applications/frames/spans.ft01"),maps:[include_bytes!("programs/frames/sysv.sf01"),include_bytes!("programs/frames/windows.sf01")]},
        Entry{task:"hex-prefix",version:"search",profile:Profile::Er01,link:leaf7::linked,table:include_bytes!("programs/hex-prefix/policy.ft01"),maps:[include_bytes!("programs/hex-prefix/sysv.sf01"),include_bytes!("programs/hex-prefix/windows.sf01")]},
        Entry{task:"interlock",version:"factor",profile:Profile::Er01,link:leaf8::linked,table:include_bytes!("programs/interlock/policy.ft01"),maps:[include_bytes!("programs/interlock/sysv.sf01"),include_bytes!("programs/interlock/windows.sf01")]},
        Entry{task:"line-comments",version:"search",profile:Profile::Er01,link:leaf9::linked,table:include_bytes!("programs/line-comments/policy.ft01"),maps:[include_bytes!("programs/line-comments/sysv.sf01"),include_bytes!("programs/line-comments/windows.sf01")]},
        Entry{task:"mbox",version:"search",profile:Profile::Er01,link:leaf10::linked,table:include_bytes!("../applications/mbox/starts.ft01"),maps:[include_bytes!("programs/mbox/sysv.sf01"),include_bytes!("programs/mbox/windows.sf01")]},
        Entry{task:"members",version:"search",profile:Profile::Er01,link:leaf11::linked,table:include_bytes!("../applications/members/members.ft01"),maps:[include_bytes!("programs/members/sysv.sf01"),include_bytes!("programs/members/windows.sf01")]},
        Entry{task:"null-words",version:"search",profile:Profile::Er01,link:leaf12::linked,table:include_bytes!("programs/null-words/policy.ft01"),maps:[include_bytes!("programs/null-words/sysv.sf01"),include_bytes!("programs/null-words/windows.sf01")]},
        Entry{task:"numbers",version:"search",profile:Profile::Er01,link:leaf13::linked,table:include_bytes!("programs/numbers/policy.ft01"),maps:[include_bytes!("programs/numbers/sysv.sf01"),include_bytes!("programs/numbers/windows.sf01")]},
        Entry{task:"percent-codes",version:"search",profile:Profile::Er01,link:leaf14::linked,table:include_bytes!("programs/percent-codes/policy.ft01"),maps:[include_bytes!("programs/percent-codes/sysv.sf01"),include_bytes!("programs/percent-codes/windows.sf01")]},
        Entry{task:"slip-packets",version:"search",profile:Profile::Er01,link:leaf15::linked,table:include_bytes!("programs/slip-packets/policy.ft01"),maps:[include_bytes!("programs/slip-packets/sysv.sf01"),include_bytes!("programs/slip-packets/windows.sf01")]},
        Entry{task:"words",version:"search",profile:Profile::Er01,link:leaf16::linked,table:include_bytes!("programs/words/policy.ft01"),maps:[include_bytes!("programs/words/sysv.sf01"),include_bytes!("programs/words/windows.sf01")]},
        Entry{task:"blocks",version:"hand",profile:Profile::Ef01,link:leaf17::linked,table:include_bytes!("../applications/blocks/blocks.ft01"),maps:[include_bytes!("../applications/blocks/sysv.sf01"),include_bytes!("../applications/blocks/windows.sf01")]},
        Entry{task:"blocks",version:"compact",profile:Profile::Ef01,link:leaf18::linked,table:include_bytes!("../applications/blocks/blocks.ft01"),maps:[include_bytes!("../applications/blocks/specialization/sysv.sf01"),include_bytes!("../applications/blocks/specialization/windows.sf01")]},
        Entry{task:"frames",version:"hand",profile:Profile::Er01,link:leaf19::linked,table:include_bytes!("../applications/frames/spans.ft01"),maps:[include_bytes!("../applications/frames/sysv.sf01"),include_bytes!("../applications/frames/windows.sf01")]},
        Entry{task:"mbox",version:"hand",profile:Profile::Er01,link:leaf20::linked,table:include_bytes!("../applications/mbox/starts.ft01"),maps:[include_bytes!("../applications/mbox/sysv.sf01"),include_bytes!("../applications/mbox/windows.sf01")]},
        Entry{task:"members",version:"hand",profile:Profile::Er01,link:leaf21::linked,table:include_bytes!("../applications/members/members.ft01"),maps:[include_bytes!("../applications/members/sysv.sf01"),include_bytes!("../applications/members/windows.sf01")]}
    ]
}
