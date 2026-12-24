//! Traduction des instructions.

use super::*;

impl Reader {
    pub(in crate::combat::book) fn slot(&self, j: &J, default: Slot) -> Slot {
        match j.as_str().unwrap_or("") {
            "Layer" => Slot::Layer,
            "LifeTime" => Slot::Life,
            "MaxLayer" => Slot::MaxLayer,
            "CurrentShield" => Slot::Shield,
            "Count" => Slot::Count,
            _ => default,
        }
    }

    pub(in crate::combat::book) fn block(&mut self, j: &J) -> Block {
        let mut out = Vec::new();
        for x in j.as_array().cloned().unwrap_or_default().iter() {
            let Some(l) = x.as_array().filter(|l| !l.is_empty()) else { continue };
            let null = J::Null;
            let a = l.get(1).unwrap_or(&null);
            let t = l[0].as_str().unwrap_or("").to_string();
            self.seen.known.0 += 1;
            self.seen.known.1 += 1;
            self.op(&t, a, &mut out);
        }
        out.into()
    }

    pub(in crate::combat::book) fn add_mod(&mut self, name: Sym, who: Aim, a: &J) -> AddMod {
        AddMod {
            who,
            name,
            life: self.opt(&a["LifeTime"]),
            layers: self.opt(&a["LayerAddWhenStack"]),
            max: self.opt(&a["MaxLayer"]),
            count: self.opt(&a["Count"]),
            chance: self.opt(&a["Chance"]),
            now: a["LifeStepImmediately"] == true,
            inherit: match a["InheritCaster"].as_str() {
                Some("TargetSelf") => Some(true),
                Some("CasterSelf") => Some(false),
                _ => None,
            },
            vars: self.vars(&a["DynamicValues"]),
            done: self.block(&a["SuccessTaskList"]),
            failed: self.block(&a["FailTaskList"]),
            any_state: a["AliveOnly"] == false,
        }
    }

    pub(in crate::combat::book) fn op(&mut self, t: &str, a: &J, out: &mut Vec<Op>) {
        let text = |k: &str| a[k].as_str().unwrap_or("").to_string();
        let who = |me: &mut Self| me.aim_or(&a["TargetType"], Aim::Caster);
        let on = |me: &mut Self| me.aim_or(&a["TargetType"], Aim::Owner);
        let add = a["ModifyFunction"] == "Add";
        let op = match t {
            "AddModifier" => {
                let name = self.cite(2, &text("ModifierName"));
                let who = who(self);
                Op::Add(Box::new(self.add_mod(name, who, a)))
            }
            "RemoveModifier" => Op::Remove { who: who(self), name: self.sym(&text("ModifierName")), mine: a["OnlyRemoveCasterAdded"] == true },
            "RemoveSelfModifier" => Op::RemoveSelf,
            "RemoveModifierByBehaviorFlag" => Op::RemoveFlag { who: who(self), flags: self.flags(&a["ModifierBehaviorFlags"]) },
            "DispelStatus" => Op::Dispel { who: who(self), flags: self.flags(&a["BehaviorFlags"]) },
            "PredicateTaskList" => Op::If {
                test: self.test(&a["Predicate"]),
                yes: self.block(&a["SuccessTaskList"]),
                no: self.block(&a["FailedTaskList"]),
            },
            "DefineDynamicValue" => Op::Set {
                who: self.aim_or(&a["TargetType"], Aim::Here),
                key: key(&a["DynamicKey"]),
                scope: if a["ContextScope"].is_null() { Scope::Auto } else { self.scope(&a["ContextScope"]) },
                value: self.val(&a["ResetValue"]),
            },
            "SetDynamicValue" => Op::Set {
                who: self.aim_or(&a["TargetType"], Aim::Here),
                key: key(&a["DynamicKey"]),
                scope: self.scope(&a["ContextScope"]),
                value: self.val(&a["Value"]),
            },
            "SetDynamicValueByAddValue" => Op::AddVar {
                who: self.aim_or(&a["TargetType"], Aim::Here),
                key: key(&a["Key"]),
                scope: self.scope(&a["ContextScope"]),
                value: self.val(&a["AddValue"]),
                min: self.opt(&a["Min"]),
                max: self.opt(&a["Max"]),
            },
            "SetDynamicValueByProperty" => Op::ReadProp {
                who: self.aim_or(&a["ReadTargetType"], Aim::Caster),
                key: key(&a["DynamicKey"]),
                scope: self.scope(&a["ContextScope"]),
                prop: self.prop(&text("Value")),
            },
            "SetDynamicValueByHPRatio" => Op::ReadHp { who: self.aim(&a["ReadTargetType"]), key: key(&a["DynamicKey"]) },
            "SetDynamicValueByCharacterCount" => Op::ReadCount {
                who: self.aim(&a["ReadTargetType"]),
                key: key(&a["DynamicKey"]),
                scope: self.scope(&a["ContextScope"]),
                alive: a["AliveOnly"] == true,
                filter: self.some_test(&a["Predicate"]).map(Box::new),
            },
            "SetDynamicValueByModifierValue" => Op::ReadMod {
                who: self.aim_or(&a["ReadTargetType"], Aim::Owner),
                name: a["ModifierName"].as_str().map(str::to_string).map(|n| self.sym(&n)),
                key: key(&a["DynamicKey"]),
                slot: self.slot(&a["ValueType"], Slot::Layer),
                k: self.opt(&a["Multiplier"]).unwrap_or(Val::K(1.0)),
            },
            "SetDynamicValueByCopying" => Op::ReadVar {
                from: self.aim(&a["FromTargetType"]),
                key: key(&a["FromDynamicKey"]),
                name: a["FromModifierName"].as_str().map(str::to_string).map(|n| self.sym(&n)),
                to: self.aim_or(&a["ToTargetType"], Aim::Caster),
                into: key(&a["ToDynamicKey"]),
            },
            "SetDynamicValueByVariateType" => {
                let k = key(&a["DynamicKey"]);
                match a["VariateType"].as_str().unwrap_or("") {
                    "CurWaveIndex" => Op::ReadWave(k),
                    "ParamValue" => Op::ReadParam(k),
                    "ParamValue2" => Op::ReadClock(k),
                    "MaxMonsterPhase" => Op::ReadPhases { who: self.aim(&a["ReadTargetType"]), key: k },
                    "TargetCharacterID" => Op::ReadId { who: self.aim(&a["ReadTargetType"]), key: k },
                    _ => Op::Unknown(self.miss(t)),
                }
            }
            "SetDynamicValueByFormationIndex" => Op::ReadPlace { who: self.aim(&a["ReadTargetType"]), key: key(&a["DynamicKey"]) },
            "SetDynamicValueByDamageDataProperty" => {
                Op::ReadDamage { key: key(&a["DynamicKey"]), scope: self.scope(&a["ContextScope"]) }
            }
            "SetDynamicValueByBPChange" => Op::ReadSp { key: key(&a["DynamicKey"]), scope: self.scope(&a["ContextScope"]) },
            "SetModifierDynamicValue" => Op::SetModVar {
                who: on(self),
                name: self.sym(&text("ModifierName")),
                key: key(&a["DynamicKey"]),
                value: self.val(&a["NewValue"]),
                add,
            },
            "SetModifierValue" => Op::SetModSlot {
                who: on(self),
                name: a["ModifierName"].as_str().map(str::to_string).map(|n| self.sym(&n)),
                slot: self.slot(&a["ValueType"], Slot::Count),
                value: self.opt(&a["Value"]).unwrap_or(Val::K(-1.0)),
                add,
            },
            "Retarget" => Op::Each {
                who: who(self),
                filter: self.some_test(&a["Predicate"]),
                max: self.opt(&a["MaxNumber"]),
                random: a["ByRandom"] == true,
                limbo: a["IncludeLimbo"] == true,
                body: self.block(&a["TaskList"]),
                none: self.block(&a["FailedTaskList"]),
            },
            "RetargetList" => Op::List {
                who: who(self),
                filter: self.some_test(&a["Predicate"]),
                max: self.opt(&a["MaxNumber"]),
                random: a["ByRandom"] == true,
                body: self.block(&a["TaskList"]),
                none: self.block(&a["FailedTaskList"]),
            },
            "Remodifier" => Op::OnMod {
                who: who(self),
                name: self.sym(&text("ModifierName")),
                by: (!a["CasterFilter"].is_null()).then(|| self.aim(&a["CasterFilter"])),
                filter: self.some_test(&a["PredicateFilter"]),
                max: self.opt(&a["MaxNumber"]),
                body: self.block(&a["TaskList"]),
                none: self.block(&a["FailedTaskList"]),
            },
            "ConditionLoopExecuteTaskList" => Op::While { test: self.test(&a["Predicate"]), body: self.block(&a["TaskList"]) },
            "SetDynamicValueByMaxBP" => Op::ReadSpMax(key(&a["DynamicKey"])),
            "SetDynamicValueByElationPoint" => Op::ReadPunch { key: key(&a["DynamicKey"]), scope: self.scope(&a["ContextScope"]) },
            "SetDynamicValueByChangeValue" => Op::ReadChange(key(&a["DynamicKey"])),
            "SetControlSkillMapping" => Op::Prefer { who: on(self), name: self.sym(&text("SkillTriggerKey")) },
            "ModifyHealData" => Op::ScaleHeal(self.val(&a["Target_HealTakenRatio"])),
            "ReduceStanceRatio" => Op::CutStance { who: who(self), ratio: self.val(&a["ReduceValue"]) },
            "TriggerStanceCountDown" => Op::Break(who(self)),
            "RemoveShield" => Op::Shield { who: who(self), value: Val::K(0.0), add: false },
            "HitDamageSplit" if a["SelfSplitRatio"] == 0 && a["TargetSplitRatio"] == 1 => {
                Op::ShareHp { main: self.aim(&a["SplitTarget"]), subs: Aim::Owner, tied: false }
            }
            "LoopExecuteTaskList" | "LoopExecuteTaskListWithInterval" => {
                Op::Loop { n: self.val(&a["MaxLoopCount"]), body: self.block(&a["TaskList"]) }
            }
            "SwitchCaseByDynamicValue" => {
                let l = a["CaseTaskList"].as_array().cloned().unwrap_or_default();
                Op::Switch {
                    on: self.val(&a["Switch"]),
                    cases: l.iter().map(|c| (self.val(&c["Case"]), self.block(&c["TaskList"]))).collect(),
                    other: self.block(&a["DefaultTaskList"]),
                }
            }
            "SwitchCaseByAttackDamageType" => {
                let l = a["CaseTaskList"].as_array().cloned().unwrap_or_default();
                Op::SwitchElement {
                    cases: l
                        .iter()
                        .filter_map(|c| Some((element(c["Case"].as_str()?)?, self.block(&c["TaskList"]))))
                        .collect(),
                }
            }
            "RandomConfig" => {
                let (o, l) = (a["OddsList"].as_array().cloned().unwrap_or_default(), a["TaskList"].as_array().cloned().unwrap_or_default());
                // Une branche réduite à de l'affichage a disparu : la liste n'est plus alignée.
                if !l.is_empty() && l.len() != o.len() {
                    self.miss("tirage incomplet");
                }
                Op::Random {
                    odds: o.iter().map(|x| self.val(x)).collect(),
                    bodies: l.iter().map(|x| self.block(&J::Array(vec![x.clone()]))).collect(),
                    n: self.opt(&a["RandomCount"]),
                }
            }
            "PerformDelayExecute" => Op::Block(self.block(&a["PerformTaskList"])),
            "AddBuffPerform" | "SequenceConfig" => Op::Block(self.block(&a["TaskList"])),
            // Le moteur joue lui-même les Moments d'Aha.
            "IncludeTaskListTemplate" if a["Name"] == "Elation_StartElationTime" => {
                Op::Aha(self.vars(&a["DynamicValues"]).first().map_or(Val::K(0.0), |v| v.1.clone()))
            }
            "IncludeTaskListTemplate" => Op::Template {
                name: self.cite(1, &text("Name")),
                param: (!a["ParamTarget"].is_null()).then(|| self.aim(&a["ParamTarget"])),
                vars: self.vars(&a["DynamicValues"]),
            },
            "TriggerAbility" => {
                if text("AbilityName").contains("Camera") {
                    return;
                }
                Op::Cast {
                    who: who(self),
                    target: (!a["AbilityInherentTargetType"].is_null()).then(|| self.aim(&a["AbilityInherentTargetType"])),
                    ability: self.cite(3, &text("AbilityName")),
                    vars: self.vars(&a["DynamicValues"]),
                }
            }
            "TriggerParallelAbility" => {
                for x in a["ParallelAbilityList"].as_array().cloned().unwrap_or_default() {
                    let n = x["AbilityName"].as_str().unwrap_or("").to_string();
                    let op = Op::Cast {
                        who: self.aim(&x["TargetType"]),
                        target: (!x["AbilityInherentTargetType"].is_null()).then(|| self.aim(&x["AbilityInherentTargetType"])),
                        ability: self.cite(3, &n),
                        vars: Box::default(),
                    };
                    out.push(op);
                }
                return;
            }
            "TurnInsertAbility" => Op::Insert(Box::new(Insert {
                ability: self.cite(3, &text("AbilityName")),
                who: (!a["TargetType"].is_null()).then(|| self.aim(&a["TargetType"])),
                target: (!a["AbilityTarget"].is_null()).then(|| self.aim(&a["AbilityTarget"])),
                priority: match a["InsertAbilityPriority"].as_str().unwrap_or("") {
                    "MonsterForceKill" => 0,
                    "MonsterDeathRattle" | "MonsterDeathRattleTogether" => 1,
                    "MonsterChangePhase" => 2,
                    "MonsterReviveSelf" | "MonsterReviveOthers" => 3,
                    "MonsterChangeState" => 4,
                    "MonsterBattleCry" => 5,
                    "MonsterBuffSelf" | "MonsterBuffOthers" => 6,
                    "MonsterInsertAttackSelf" | "MonsterInsertAttackOthers" => 7,
                    _ => 8,
                },
                abort: self.flags(&a["AbortBehaviorFlags"]),
                limbo: matches!(a["OwnerAliveState"].as_str(), Some("Mask_AliveOrLimbo" | "Mask_AliveOrRevivable" | "Anyone")),
                check: self.some_test(&a["ActivePredicate"]),
                unused: (a["PreCheck"][0] == "TurnInsertAbilityCondition").then(|| self.val(&a["PreCheck"][1]["Count"])),
                vars: self.vars(&a["DynamicValues"]),
                act: None,
            })),
            "TurnInsertAction" => Op::Insert(Box::new(Insert {
                ability: 0,
                who: (!a["TargetType"].is_null()).then(|| self.aim(&a["TargetType"])),
                target: None,
                priority: 8,
                abort: 0,
                limbo: false,
                check: None,
                unused: None,
                vars: self.vars(&a["DynamicValues"]),
                act: Some(self.sym(a["SkillType"].as_str().and_then(|s| s.strip_prefix("Control")).unwrap_or(""))),
            })),
            "UseSkillOneMore" => Op::Again,
            "CreateBattleEvent" => Op::Event {
                id: self.call(a["EventID"].as_u64().unwrap_or(0) as u32),
                vars: self.vars(&a["DynamicValues"]),
                then: self.block(&a["OnBattleEventCreate"]),
            },
            "AbortInsertAbility" => Op::AbortInsert { who: self.aim(&a["TargetFilter"]), ability: self.sym(&text("AbilityName")) },
            "DamageByAttackProperty" => {
                let h = &a["AttackProperty"][1];
                let base = match h["FormulaType"].as_str() {
                    Some("ByMaxHP") => Base::SelfHp,
                    Some("ByDefenderMaxHP") => Base::TargetHp,
                    None => Base::Attack,
                    Some(o) => {
                        self.miss(&format!("formule {o}"));
                        Base::Attack
                    }
                };
                let kind = h["AttackType"].as_str().unwrap_or("Normal").to_string();
                let one = |me: &mut Self, k: &str, d: f64| me.opt(&h[k]).unwrap_or(Val::K(d));
                Op::Damage {
                    who: self.aim_or(&a["TargetType"], Aim::AbilityTarget),
                    hit: Box::new(Hit {
                        el: h["DamageType"].as_str().and_then(element).unwrap_or(0),
                        ratio: one(self, "DamagePercentage", 0.0),
                        flat: one(self, "DamageValue", 0.0),
                        base,
                        split: one(self, "HitSplitRatio", 1.0),
                        energy: one(self, "SPHitRatio", if h["HitSplitRatio"].is_null() { 1.0 } else { 0.0 }),
                        kind: self.sym(&kind),
                        stance: one(self, "StanceValue", 0.0),
                        bare: h["FinalFormulaType"] == "ByBaseDamage",
                    }),
                }
            }
            "LoseHPByRatio" => Op::LoseHp { who: who(self), ratio: self.val(&a["Ratio"]), floor: self.opt(&a["Floor"]), blocked: a["ConsumeShield"] == true },
            "HealHP" => Op::Heal {
                who: who(self),
                ratio: self.val(&a["HealPercentage"]),
                flat: self.val(&a["ModifyValue"]),
                by_healer: a["FormulaType"] == "HealByHealerMaxHP",
            },
            "SetHP" => Op::SetHp { who: who(self), ratio: self.opt(&a["ModifyRatio"]), value: self.opt(&a["ModifyValue"]) },
            "EnableNegativeHP" => Op::BelowZero,
            "LockTargetHP" => Op::LockUnit { who: who(self), key: self.sym(&text("LockKey")), floor: Some(self.val(&a["Threshold"])) },
            "UnlockTargetHP" => Op::LockUnit { who: who(self), key: self.sym(&text("LockKey")), floor: None },
            "LoseHP" => Op::LoseFlat { who: who(self), by: self.aim_or(&a["SourceType"], Aim::Caster), value: self.val(&a["DamageValue"]) },
            "LockHP" => Op::LockHp { floor: self.val(&a["Threshold"]) },
            "DefineHPSharedGroup" => Op::ShareHp { main: self.aim(&a["MainTarget"]), subs: self.aim(&a["SubTargets"]), tied: a["CanMakeSubDie"] != false },
            "ClearHPSharedGroup" => Op::UnshareHp(self.aim(&a["MainTarget"])),
            "StackProperty" => {
                let prop = self.prop(&text("Property"));
                Op::Property { who: on(self), prop, value: self.val(&a["PropertyValue"]) }
            }
            "StackWeakResistance" => {
                let l = a["StackResistanceList"].as_array().cloned().unwrap_or_default();
                Op::Resist {
                    who: on(self),
                    list: l.iter().filter_map(|x| Some((element(x["DamageType"].as_str()?)?, self.val(&x["Value"])))).collect(),
                }
            }
            "StackStatusResistance" => {
                Op::FlagResist { who: on(self), flag: self.flags(&a["BehaviorFlag"]), value: self.val(&a["Resistance"]) }
            }
            "ModifyActionDelay" => {
                if a["AddNormalizedValue"].is_null() {
                    Op::RawDelay { who: who(self), by: self.val(&a["AddValue"]) }
                } else {
                    Op::Delay { who: who(self), by: self.val(&a["AddNormalizedValue"]) }
                }
            }
            "ResetActionDelay" => Op::SetDelay { who: who(self), to: Val::K(1.0), raw: false },
            "SetActionDelay" if a["NormalizedValue"].is_null() => Op::SetDelay { who: who(self), to: self.val(&a["Value"]), raw: true },
            "SetActionDelay" => Op::SetDelay { who: who(self), to: self.val(&a["NormalizedValue"]), raw: false },
            "ModifyCurrentSkillDelayCost" => Op::TurnCost(self.val(&a["NormalizedValue"])),
            "LockTargetActionDelay" => Op::LockDelay { who: who(self), on: a["Lock"] != false },
            "SetupActionDelayLink" | "ForceSyncActionDelayLink" => {
                Op::Link { main: self.aim(&a["LinkOwner"]), follower: self.aim(&a["Follower"]) }
            }
            "ReleaseActionDelayLink" => Op::Link { main: Aim::None, follower: self.aim(&a["Follower"]) },
            "LockActionDelayChange" => Op::LockDelay { who: self.aim(&a["LockTargetType"]), on: a["IsLock"] != false },
            "SetEntityActionState" => Op::Playable { who: who(self), on: a["ActionState"] != false },
            "SummonMonster" => {
                let l = a["SummonMonsterDataList"].as_array().cloned().unwrap_or_default();
                Op::Summon {
                    list: l
                        .iter()
                        .map(|x| {
                            let m = if x["MonsterIDFromCustomValue"].is_null() {
                                MonsterRef::Id(self.val(&x["MonsterID"]))
                            } else {
                                MonsterRef::Var(key(&x["MonsterIDFromCustomValue"]))
                            };
                            (m, spot(&x["LocationType"]))
                        })
                        .collect(),
                    delay: self.opt(&a["DelayRatio"]),
                }
            }
            "ForceKill" => Op::Kill { who: who(self), silent: a["MuteAllTriggerDeath"] == true },
            "SetDieImmediately" => Op::Vanish(who(self)),
            "SetMonsterPhase" => Op::Phase { who: who(self), set: (a["SetMode"] != "Inc").then(|| self.opt(&a["PhaseNum"]).unwrap_or(Val::K(1.0))) },
            "StackWeakness" if a["OPType"] == "Protected" => Op::Guard { who: who(self), els: elements(&a["WeakList"]) },
            "StackWeakness" => Op::Weak { who: who(self), els: elements(&a["WeakList"]) },
            "ClearWeakness" if a["OPType"] == "Protected" => Op::Unguard { who: who(self), els: elements(&a["WeakList"]) },
            "ClearWeakness" => Op::Unweak { who: who(self), els: elements(&a["WeakList"]) },
            "ExitBreakState" => Op::EndBreak(who(self)),
            "TriggerBreak" => Op::Break(who(self)),
            "ResetStance" => Op::ResetStance(who(self)),
            "DamageStance" => {
                let who = &a["DefenderTargetType"];
                // Celui qui l'a invoqué, ou un boss nommé (« …_Self ») : pas soi-même.
                self.seen.lever |= who.as_str().is_some_and(|w| w.ends_with("Summoner") || w.ends_with("_Self"));
                Op::Stance { who: self.aim_or(who, Aim::Owner), value: self.val(&a["StanceValue"]) }
            }
            "ModifySPNew" => {
                let who = who(self);
                for (k, share, set) in [
                    ("AddValue", false, false),
                    ("FixedAddValue", false, false),
                    ("AddMaxSPRatio", true, false),
                    ("FixedAddMaxSPRatio", true, false),
                    ("SetMaxSPRatio", true, true),
                ] {
                    if let Some(value) = self.opt(&a[k]) {
                        out.push(Op::Energy { who: who.clone(), value, share, set });
                    }
                }
                return;
            }
            "ModifySpecialSP" => Op::Energy {
                who: who(self),
                value: self.val(if a["FixedAddValue"].is_null() { &a["AddValue"] } else { &a["FixedAddValue"] }),
                share: false,
                set: false,
            },
            "SetActionDelayNearTarget" => Op::Follow { who: who(self), lead: self.aim(&a["NearTargetType"]) },
            "TeamAction" if a["Activated"] == false => return,
            "TeamAction" => Op::Command { by: self.test(&a["ActorPredicate"]), on: self.test(&a["TargetPredicate"]) },
            "LockStance" if a["StanceValueRatio"] == 0 => Op::LockStance,
            "ModifyTeamBoostPoint" => Op::Sp(self.val(&a["ModifyValue"])),
            "ModifyTeamBoostPointMax" => Op::SpMax(self.val(&a["ModifyValue"])),
            "ModifyPunchline" => Op::Punch(self.val(&a["Value"])),
            "InitShield" => Op::Shield { who: who(self), value: self.val(&a["ShieldValue"]), add: false },
            "ModifyShield" => Op::Shield { who: who(self), value: self.val(&a["FormulaValue"]), add: true },
            "AttachSkillTypeDisable" => {
                let l = a["Types"].as_array().cloned().unwrap_or_default();
                let has = |s: &str| l.iter().any(|x| x == s);
                Op::NoSkill { who: on(self), ult: has("Ultra"), skill: has("Skill"), basic: has("Normal") }
            }
            "SetTargetUniqueName" => Op::Unique { who: who(self), name: self.sym(&text("UniqueName")) },
            "SetTargetTeamLocation" => Op::Move { who: who(self), spot: spot(&a["Location"]) },
            // Reste dans son camp : seul son placement à l'écran change.
            "RemoveEntityFromTeamFormation" if a["RemainInTeam"] == true => return,
            "RemoveEntityFromTeamFormation" => Op::Leave(who(self)),
            "AddEntityToTeamFormation" => Op::Join(who(self)),
            "AttachEntityUnselectable" => Op::Untargetable { who: Some(on(self)), when: None },
            "StackCustomUnselectable" => Op::Untargetable { who: None, when: self.some_test(&a["Condition"]) },
            "ModifyDamageData" => {
                if let Some(v) = self.opt(&a["AttackData_ConstFinalDamage"]) {
                    out.push(Op::FinalHit(v));
                }
                let l: Vec<_> = a
                    .as_object()
                    .into_iter()
                    .flatten()
                    .filter_map(|(k, x)| k.split_once('_').filter(|(s, _)| *s != "AttackData").map(|(_, p)| (p.to_string(), x.clone())))
                    .collect();
                if l.is_empty() {
                    return;
                }
                Op::ScaleHit(l.iter().map(|(p, x)| (self.prop(p), self.val(x))).collect())
            }
            "AddStageAbilityByName" => Op::Passive(self.cite(3, &text("StageAbilityName"))),
            "OwnerEntityAddAbility" => Op::Learn(self.cite(3, &text("AbilityName"))),
            "TriggerModifierCustomEvent" => Op::Custom {
                who: who(self),
                kind: a["EventType"]["Value"].as_i64().unwrap_or(0),
                key: (!a["DynamicKey"].is_null()).then(|| key(&a["DynamicKey"])),
                value: self.opt(&a["Value"]),
            },
            "SelectAISkillTarget" => Op::Pick { skill: self.sym(&text("SkillName")), by: self.selector(&a["Selector"]) },
            "UseSkill" => Op::Use(self.sym(&text("SkillName"))),
            "UseSequencedSkill" => Op::UseSequence,
            // Le moteur lance lui-même l'attaque d'un intervenant dont la jauge est pleine.
            "AutoUseUltraSkill" => return,
            // Sans effet sur l'issue du combat.
            "SkillExecutionStart" | "CharacterChangePhase" | "SetResilience" | "WaitFor" | "ToggleSkillPreShow" | "AbortModifierPhasePerform"
            | "SetStanceCount" | "ResetTeammateAttackPerform" | "StackAttackSign" | "OverrideMonsterRankScore" | "LockBattleOperation"
            | "SetBpFeature" | "RemoveBpFeature" | "SetSignedAngleByTarget" | "StartAim" | "StopAim" | "TutorialTaskUnlock"
            | "ChangeMonsterHeadIcon" | "ChangeCharacterConfigParam" | "SwitchBattleArea" | "SetBaseHitStateSpeed"
            | "PlayMonsterHPBarTween" | "ModifyCharacterOutlineTargetRender" | "WaitSkillPerformAbilityFinish"
            | "DestroyBattleCharacter" | "RetargetPerSequence" | "SetDynamicEntityParam" | "ModifyShieldMax"
            | "SetTriggeredFormationAssetAutoCenter" | "ClearEntityUniqueName" | "SetTeammateAttackFormation" | "ReinitProperty"
            | "ModifierRefreshProperty" | "ShowBossHint" | "SetMonsterNameBoardMaxBuffCount" | "ShowAttackTime"
            // Noms masqués par la source : message à l'écran, capture d'image, points de Fiction pure.
            | "ShowBattleSkillEnhanced" | "CLMMOEFOCNP" | "MJHAGGNNBIK" | "DCMCOOMJFNC" | "IHJOIKOLCBG" | "PlayAndWaitRogueSimpleTalk" => return,
            _ => Op::Unknown(self.miss(t)),
        };
        out.push(op);
    }
}
