//! Traduction des ennemis : états, capacités et décisions.

use super::*;

impl Reader {
    pub(in crate::combat::book) fn selector(&mut self, j: &J) -> Selector {
        let null = J::Null;
        let a = j.get(1).unwrap_or(&null);
        let not = a["InverseResultFlag"] == true;
        let t = j[0].as_str().unwrap_or("").to_string();
        match t.as_str() {
            "AIModifierNameSelector" => Selector::Has { name: self.sym(a["ModifierName"].as_str().unwrap_or("")), not },
            "AITaskTargetTypeSelector" => Selector::In { who: self.aim(&a["TargetType"]), not },
            "AIMonsterIDSelector" => Selector::Ids {
                ids: a["MonsterIDList"].as_array().map_or(Box::default(), |l| l.iter().filter_map(|x| x.as_u64().map(|x| x as u32)).collect()),
                not,
            },
            "AIComposeSelector" => {
                let l: Box<[Selector]> = a["SelectorList"].as_array().cloned().unwrap_or_default().iter().map(|x| self.selector(x)).collect();
                if a["ComposeType"] == "ByOr" {
                    Selector::Any(l)
                } else {
                    Selector::All(l)
                }
            }
            "AIMonsterRankSelector" => Selector::Rank,
            "AIComplexSkillAISelector" => Selector::Free,
            _ => {
                self.miss(&t);
                Selector::Free
            }
        }
    }

    pub(in crate::combat::book) fn choice(&mut self, j: &J) -> Choice {
        let a = &j[1];
        let score = a["ConsiderAxisList"]
            .as_array()
            .cloned()
            .unwrap_or_default()
            .iter()
            .map(|x| {
                let b = &x[1];
                match x[0].as_str().unwrap_or("") {
                    "CheckPredicateAxis" => (self.test(&b["Predicate"]), b["SuccessScore"].as_f64().unwrap_or(1.0)),
                    "CheckSkillUsabilityAxis" => (
                        Test::Usable {
                            skill: self.sym(b["SkillName"].as_str().unwrap_or("")),
                            first: b["InitialCD"].as_f64().unwrap_or(1.0),
                            every: b["CD"].as_f64().unwrap_or(1.0),
                        },
                        b["CheckScore"].as_f64().unwrap_or(1.0),
                    ),
                    "ChoseSequencedSkillAxis" => (Test::Const(true), b["CheckScore"].as_f64().unwrap_or(1.0)),
                    t => {
                        let t = t.to_string();
                        (Test::Unknown(self.miss(&t)), 1.0)
                    }
                }
            })
            .collect();
        let what = match a["DecisionList"].as_array() {
            Some(l) => {
                let k = self.groups;
                self.groups += 1;
                Plan::Steps(k, l.clone().iter().map(|x| self.choice(x)).collect())
            }
            None => Plan::Do(self.block(&J::Array(vec![a["RootTask"].clone()]))),
        };
        Choice { score, weight: a["Weight"].as_f64().unwrap_or(1.0), what }
    }

    pub(in crate::combat::book) fn modifier(&mut self, name: Sym, j: &J) -> Modifier {
        let stacking = match j["Stacking"].as_str().unwrap_or("") {
            "ReplaceByCaster" => Stacking::PerCaster,
            "Multiple" => Stacking::Many,
            "Merge" | "Refresh" => Stacking::Keep,
            "Prolong" => Stacking::Prolong,
            "ReplaceButKeepLifeTime" => Stacking::KeepLife,
            "RetainGlobalLatestUnique" => Stacking::OnlyOne,
            _ => Stacking::Replace,
        };
        let mut on = Vec::new();
        for c in j["on"].as_array().cloned().unwrap_or_default() {
            let n = c[0].as_str().unwrap_or("").to_string();
            if n.ends_with("_CL") {
                continue;
            }
            match On::by_name(&n) {
                Some(on_) => on.push(Reaction { on: on_, priority: c[1].as_i64().unwrap_or(0) as i32, body: self.block(&c[2]) }),
                None => {
                    self.seen.known.1 += 1;
                    self.seen.known.0 += 1;
                    self.miss(&format!("moment {n}"));
                }
            }
        }
        let aura = j["AdditionConfig"]["SubModifierList"]
            .as_array()
            .cloned()
            .unwrap_or_default()
            .iter()
            .map(|x| {
                let (name, who) = (self.cite(2, x["Name"].as_str().unwrap_or("")), self.aim(&x["TargetType"]));
                self.add_mod(name, who, x)
            })
            .collect();
        let mut watch = Vec::new();
        let list = |v: &J| v.as_array().cloned().unwrap_or_default();
        let vars = list(&j["OnDynamicValueChange"]);
        let vars = vars.iter().flat_map(|w| {
            let unit = matches!(w["ContextScope"].as_str(), Some("ContextOwner" | "TargetEntity"));
            list(&w["Ranges"]).into_iter().map(move |r| (key(&w["Key"]), unit, r))
        });
        let punch = list(&j["OnElationPointChange"]).into_iter().map(|r| (PUNCH, true, r));
        for (key, unit, r) in vars.chain(punch).collect::<Vec<_>>() {
            let w = Watch {
                key,
                unit,
                min: self.val(&r["Min"]),
                max: self.val(&r["Max"]),
                enter: self.block(&r["OnEnterRange"]),
                change: self.block(&r["OnChange"]),
                exit: self.block(&r["OnExitRange"]),
            };
            if !(w.enter.is_empty() && w.change.is_empty() && w.exit.is_empty()) {
                watch.push(w);
            }
        }
        let mut sense = Vec::new();
        for w in list(&j["OnAbilityPropertyChange"]) {
            let prop = self.prop(w["Property"].as_str().unwrap_or(""));
            for r in list(&w["Ranges"]) {
                let w = Watch {
                    key: 0,
                    unit: true,
                    min: self.val(&r["Min"]),
                    max: self.val(&r["Max"]),
                    enter: self.block(&r["OnEnterRange"]),
                    change: self.block(&r["OnChange"]),
                    exit: self.block(&r["OnExitRange"]),
                };
                sense.push((prop, w));
            }
        }
        Modifier {
            name,
            bad: false,
            good: false,
            flags: self.flags(&j["BehaviorFlagList"]),
            stacking,
            max: self.opt(&j["MaxLayer"]),
            layers: self.opt(&j["LayerAddWhenStack"]),
            life: self.opt(&j["LifeTime"]),
            count: self.opt(&j["Count"]),
            at_start: j["LifeStepMoment"] == "ModifierPhase1End",
            vars: self.reads(&j["DynamicValues"]),
            hears: on.iter().fold(0, |a, r| a | r.on.bit()),
            on: on.into(),
            aura,
            watch: watch.into(),
            sense: sense.into(),
        }
    }

    pub(in crate::combat::book) fn beast(&mut self, id: u32, r: RawBeast) -> Beast {
        self.groups = 0;
        let mut skills: Vec<_> = r.skills.into_iter().collect();
        skills.sort_by(|a, b| a.0.cmp(&b.0));
        let skills = skills
            .into_iter()
            .map(|(n, s)| Skill {
                name: self.sym(&n),
                label: s.name,
                ability: self.sym(&s.ability),
                reach: match s.target.as_str() {
                    "AllEnemy" => SkillReach::Enemies,
                    "Caster" => SkillReach::Caster,
                    "FriendSelect" | "LightSelect" => SkillReach::Friend,
                    "AllTeamMember" | "AllLightMember" => SkillReach::Friends,
                    _ => SkillReach::Enemy,
                },
                kind: self.sym(if s.kind.is_empty() { "Normal" } else { &s.kind }),
                energy: s.energy,
                filter: (!s.filter.is_null()).then(|| self.aim(&s.filter)),
                when: s.when.iter().map(|(k, v, yes)| (key(&J::String(k.clone())), *v, *yes == 1)).collect(),
                cd: [s.cd.first().copied().unwrap_or(1.0), s.cd.get(1).copied().unwrap_or(1.0)],
            })
            .collect();
        Beast {
            id,
            name: r.name,
            template: r.template,
            group: r.group,
            rank: r.rank,
            delay: r.delay,
            bars: r.stances.max(1),
            phases: r.phases.max(1),
            bulk: r.bulk,
            resist: r.resist.iter().map(|(k, v)| (self.flag(k), *v)).collect(),
            skills,
            passives: r.passives.iter().map(|s| self.sym(s)).collect(),
            stock: r.stock.iter().map(|s| self.sym(s)).collect(),
            vars: r.vars.iter().map(|(k, v)| (key(&J::String(k.clone())), *v)).collect(),
            params: r.params,
            ai: r.ai.iter().map(|x| self.choice(x)).collect(),
            groups: self.groups,
            sequence: r.sequence.iter().map(|s| self.sym(s)).collect(),
            gaps: Vec::new(),
            known: (0, 0),
            lever: false,
            rename: r
                .rename
                .values()
                .flatten()
                .map(|(a, b)| (self.sym(a), self.sym(b)))
                .collect(),
            base: [1, 2, 3].map(|i| r.base.get(i).copied().unwrap_or(0.0)),
            joins: r.kind == "DummyCharacter",
            dark: r.team == "TeamDark",
        }
    }
}
