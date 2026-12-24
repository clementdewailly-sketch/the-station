//! Traduction des conditions.

use super::*;

impl Reader {
    pub(in crate::combat::book) fn tests(&mut self, j: &J) -> Box<[Test]> {
        j.as_array().cloned().unwrap_or_default().iter().map(|x| self.test(x)).collect()
    }

    pub(in crate::combat::book) fn some_test(&mut self, j: &J) -> Option<Test> {
        (!j.is_null()).then(|| self.test(j))
    }

    pub(in crate::combat::book) fn test(&mut self, j: &J) -> Test {
        let Some(l) = j.as_array().filter(|l| !l.is_empty()) else { return Test::Const(true) };
        let null = J::Null;
        let a = l.get(1).unwrap_or(&null);
        let t = l[0].as_str().unwrap_or("").to_string();
        self.seen.known.0 += 1;
        self.seen.known.1 += 1;
        let r = self.test_of(&t, a);
        if a["Inverse"] == true {
            Test::Not(r.into())
        } else {
            r
        }
    }

    pub(in crate::combat::book) fn test_of(&mut self, t: &str, a: &J) -> Test {
        let who = |me: &mut Self| me.aim_or(&a["TargetType"], Aim::Caster);
        let text = |k: &str| a[k].as_str().unwrap_or("").to_string();
        let cmp = self.cmp(&a["CompareType"]);
        match t {
            "ByAnd" => Test::All(self.tests(&a["PredicateList"])),
            "ByAny" => Test::Any(self.tests(&a["PredicateList"])),
            "ByNot" => Test::Not(self.test(&a["Predicate"]).into()),
            "ByIsContainModifier" => {
                let n = text("ModifierName");
                let by = (!a["CasterFilter"].is_null()).then(|| self.aim(&a["CasterFilter"]));
                Test::Has { who: who(self), name: self.sym(&n), by }
            }
            "ByContainBehaviorFlag" => {
                let flags = if a["Flags"].is_null() { self.flags(&a["Flag"]) } else { self.flags(&a["Flags"]) };
                Test::Flag { who: who(self), flags, all: a["ContainType"] == "And" }
            }
            "ByCompareDynamicValue" => Test::Var {
                who: who(self),
                key: key(&a["DynamicKey"]),
                scope: self.scope(&a["ContextScope"]),
                cmp,
                value: self.val(&a["CompareValue"]),
            },
            "ByCheckCustomValueBool" => Test::Custom { who: who(self), key: key(&a["Key"]) },
            "ByCompareMonsterPhase" => Test::Phase { who: who(self), cmp, value: self.val(&a["CompareValue"]) },
            "ByCompareMonsterRank" => Test::Rank { who: who(self), cmp, value: self.val(&a["CompareValue"]) },
            "ByCompareMonsterTemplateID" => Test::Template(who(self), a["TargetMonsterTemplateID"].as_u64().unwrap_or(0) as u32),
            "ByCompareMonsterID" => Test::Monster(who(self), a["TargetMonsterID"].as_u64().unwrap_or(0) as u32),
            "ByIsBattleEventEntity" => Test::IsEvent(who(self)),
            "ByCompareBattleEventID" => Test::Monster(who(self), a["TargetBattleEventID"].as_u64().unwrap_or(0) as u32),
            "ByCompareMonsterUniqueID" => Test::Group(who(self), a["TargetMonsterUniqueID"].as_u64().unwrap_or(0) as u32),
            "ByCompareCharacterID" => Test::Character(who(self), a["TargetCharacterID"].as_u64().unwrap_or(0) as u32),
            "ByCompareHPRatio" => Test::HpRatio { who: who(self), cmp, value: self.val(&a["CompareValue"]) },
            "ByCompareHP" => Test::Hp { who: who(self), cmp, value: self.val(&a["CompareValue"]) },
            "ByCompareAbilityProperty" => {
                let p = text("Property");
                Test::Prop { who: who(self), prop: self.prop(&p), cmp, value: self.val(&a["CompareValue"]) }
            }
            "ByIsPropertyValueMinOrMax" => Test::Extreme {
                who: who(self),
                among: self.aim(&a["CompareTargetType"]),
                prop: self.prop(&text("PropertyType")),
                max: text("MinOrMax") == "Max",
            },
            "ByCompareCharacterNumber" => Test::Count {
                who: who(self),
                alive: a["AliveOnly"] != false,
                filter: self.some_test(&a["Predicate"]).map(Box::new),
                cmp,
                value: self.val(&a["CompareNumber"]),
            },
            "ByCompareTargetCount" => Test::Count {
                who: who(self),
                alive: a["AliveOnly"] == true,
                filter: None,
                cmp,
                value: self.val(&a["Number"]),
            },
            "ByCompareAliveEnemyNumber" => {
                let n = self.cite(0, "AllEnemy");
                Test::Count { who: Aim::Named(n), alive: true, filter: None, cmp, value: self.val(&a["CompareValue"]) }
            }
            "ByIsTargetValid" => Test::Valid(who(self)),
            "ByTargetTeam" => Test::Team(who(self), a["Team"] == "TeamLight"),
            "ByTargetAliveState" => Test::Life(
                who(self),
                match a["AliveStateMask"].as_str().unwrap_or("") {
                    "Bit_Limbo" => Life::Limbo,
                    "Bit_Deathrattle" => Life::Deathrattle,
                    "Mask_AliveOrLimbo" => Life::AliveOrLimbo,
                    "Bit_Alive" => Life::Alive,
                    _ => Life::Any,
                },
            ),
            "ByCompareTarget" => Test::Same(who(self), self.aim(&a["CompareType"])),
            "ByTargetListIntersects" => Test::Meets(self.aim(&a["FirstTargetType"]), self.aim(&a["SecondTargetType"])),
            "ByTargetListAny" => Test::AnyOf(who(self), self.test(&a["Predicate"]).into()),
            "ByCheckModifierCallBackName" => {
                let n = text("ModifierName");
                Test::ModIs(self.sym(&n))
            }
            "ByCheckModifierCallBackBehaviorFlag" => Test::ModFlag(self.flags(&a["Flag"])),
            "ByCompareModifierCallBackDynamicValue" => {
                Test::ModVar { key: key(&a["DynamicKey"]), cmp, value: self.val(&a["CompareValue"]) }
            }
            "ByCheckModifierCallBackModifierValue" => Test::ModLayer { cmp, value: self.val(&a["CompareValue"]) },
            "ByCompareModifierValue" => Test::ModValue {
                who: self.aim_or(&a["TargetType"], Aim::Owner),
                name: a["ModifierName"].as_str().map(str::to_string).map(|n| self.sym(&n)),
                slot: self.slot(&a["ValueType"], Slot::Count),
                cmp,
                value: self.val(&a["CompareValue"]),
            },
            "ByCompareWaveCount" => Test::Wave { cmp, value: self.val(&a["CompareValue"]) },
            "ByCompareStageType" => {
                let n = text("CurrentStageType");
                Test::Stage(self.sym(&n))
            }
            "ByRandomChance" => Test::Chance(self.val(&a["Chance"])),
            "ByIsTeamLocationIndexType" => Test::Place {
                who: who(self),
                light: a["TeamType"] == "TeamLight",
                at: match a["Type"].as_str().unwrap_or("") {
                    "Right" => Place::Right,
                    "Max" => Place::Max,
                    s if s.starts_with("Pos") => Place::Pos(s[3..].parse().unwrap_or(1)),
                    _ => Place::Left,
                },
            },
            "ByCurrentSkillType" => {
                let n = text("SkillType");
                Test::SkillKind(self.sym(if n.is_empty() { "Normal" } else { &n }))
            }
            "ByCurrentSkillName" => {
                let n = text("SkillName");
                Test::SkillName(self.sym(&n))
            }
            "ByCompareParamValue" => Test::Param { cmp, value: self.val(&a["CompareValue"]) },
            "ByCompareParamString" => {
                let n = text("CompareValue");
                Test::ParamText(self.sym(&n))
            }
            "ByHasSummonRelation" => Test::Summoned { by: self.aim(&a["SummonerType"]), who: self.aim(&a["ServantType"]) },
            "ByIsTurnOwnerEntity" => Test::TurnOwner(who(self)),
            "ByIsTurnActionEntity" => Test::TurnActor(who(self)),
            "ByIsElationSkillInsert" => Test::Comic,
            "ByCurrentTurnState" => {
                let l: Vec<&str> = a["TurnStates"].as_array().map_or(Vec::new(), |l| l.iter().filter_map(J::as_str).collect());
                if l.iter().any(|s| s.contains("Phase1")) {
                    Test::TurnStart
                } else {
                    Test::Inserted
                }
            }
            "ByTargetEntityType" => Test::Kind(
                who(self),
                match a["EntityTypeMask"].as_str().unwrap_or("") {
                    "Avatar" => Kind::Avatar,
                    "Servant" => Kind::Servant,
                    "Monster" => Kind::Monster,
                    _ => Kind::BattleEvent,
                },
            ),
            "ByCharacterDamageType" => Test::Element(who(self), element(&text("DamageType")).unwrap_or(0)),
            "ByIsDamageType" => Test::HitElement(elements(&a["DamageTypeList"])),
            "ByAttackType" => {
                let l = a["AttackTypes"].as_array().cloned().unwrap_or_default();
                Test::HitKind(l.iter().filter_map(J::as_str).map(|s| self.sym(s)).collect())
            }
            "ByCompareRedStanceCount" => Test::Bars { who: who(self), cmp, value: self.val(&a["CompareValue"]) },
            "ByIsTargetUnselectable" => Test::Hidden(who(self)),
            "ByIsTargetAbleToAction" => Test::Able(who(self)),
            "ByIsTeammate" => Test::Mate(who(self)),
            "ByCompareModifierCustomEvent" => Test::Signal(a["EventType"]["Value"].as_i64().unwrap_or(0)),
            "ByCompareSkillUsageLimit" => {
                Test::Rested { skill: self.sym(&text("IDFromTriggerKey")), every: a["ActionDelay"].as_f64().unwrap_or(0.0) }
            }
            // Avancer l'action en cours ou la prochaine revient au même : la jauge est déjà remise à zéro.
            "ByTurnOwnerActionPhaseEnd" => Test::Const(true),
            // Tout coup reçu consomme une parade tant qu'il en reste.
            "ByIsTriggeredBlockDamage" => Test::Const(true),
            // Toujours en combat ; pas d'autre invité ni de variante d'histoire.
            "ByInTurnBasedGameModeState" => Test::Const(true),
             "ByContainsParamFlag" if a["Flag"] == "IsHPChangeByDamage" => Test::Wounded,
             "ByCheckCharacterFly" | "ByContainsParamFlag"
            | "ByCompareGridFightProperty" | "ByIsSplitDamage" | "ByCompareDamageTag" | "ByIsGenderType" | "ByIsControlSkillDisable" | "ByCheckBloodLinkDead" => Test::Const(false),
            "ByCompareSomatoType" | "ByCharacterSomatoWidthType" => Test::Const(false),
            _ => {
                let s = self.miss(t);
                Test::Unknown(s)
            }
        }
    }
}
