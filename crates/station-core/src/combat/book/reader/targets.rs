//! Traduction des cibles et des propriétés.

use super::*;

impl Reader {
    pub(in crate::combat::book) fn aim(&mut self, j: &J) -> Aim {
        self.aim_or(j, Aim::Caster)
    }

    pub(in crate::combat::book) fn aim_or(&mut self, j: &J, default: Aim) -> Aim {
        match j {
            J::String(s) if s.starts_with('@') => {
                let s = s[1..].to_string();
                self.alias(&s)
            }
            J::Array(l) if !l.is_empty() => {
                let t = l[0].as_str().unwrap_or("").to_string();
                let null = J::Null;
                let a = l.get(1).unwrap_or(&null);
                self.target(&t, a)
            }
            _ => default,
        }
    }

    pub(in crate::combat::book) fn alias(&mut self, s: &str) -> Aim {
        // « A + B - C » se lit de gauche à droite.
        if let Some(i) = s.rfind([' ']).and_then(|_| s.rfind(" + ").max(s.rfind(" - ")).max(s.rfind(" | "))) {
            let (l, r) = (self.alias(s[..i].trim()), self.alias(s[i + 3..].trim()));
            return if s[i..].starts_with(" - ") { Aim::Minus(l.into(), r.into()) } else { Aim::Concat([l, r].into()) };
        }
        let mut it = s.split('.');
        let head = it.next().unwrap_or("");
        let base = match head {
            "Caster" => Aim::Caster,
            "ModifierOwnerEntity" => Aim::Owner,
            "ParamEntity" => Aim::Param,
            "ParamEntityList" => Aim::ParamList,
            "ParamEntity2" => Aim::ParamAt(1),
            "AbilityTargetEntity" => Aim::AbilityTarget,
            "LevelEntity" => Aim::Level,
            "None" => Aim::None,
            _ => Aim::Named(self.cite(0, head)),
        };
        let mut steps = vec![Step::From(base)];
        for m in it {
            steps.push(match m {
                "RemoveServant" => Step::NoServant,
                "GetServant" => Step::Servants,
                "WithServant" => Step::WithServants,
                "GetSummoner" | "GetCreator" => Step::Summoner,
                "RemoveUnselectable" => Step::NoUnselectable,
                "RemoveBattleEvent" => continue,
                "Shuffle" => Step::Shuffle,
                "GetAliveOrLimbo" => Step::AliveOrLimbo,
                "GetAlive" | "GetAliveOnly" => Step::AliveOnly,
                "GetBattleEvent" | "GetDummyEntity" | "WithBEServant" => return Aim::None,
                _ => return Aim::Unknown(self.miss(&format!("cible {m}"))),
            });
        }
        if steps.len() == 1 {
            let Some(Step::From(a)) = steps.pop() else { unreachable!() };
            return a;
        }
        Aim::Seq(steps.into())
    }

    pub(in crate::combat::book) fn target(&mut self, t: &str, a: &J) -> Aim {
        match t {
            "TargetSequence" => {
                let mut steps = Vec::new();
                for (i, x) in a["Sequence"].as_array().cloned().unwrap_or_default().iter().enumerate() {
                    let one = x.as_array().filter(|l| !l.is_empty());
                    let t = one.and_then(|l| l[0].as_str()).unwrap_or("").to_string();
                    let null = J::Null;
                    let y = one.and_then(|l| l.get(1)).unwrap_or(&null).clone();
                    let desc = y["HighestFirst"].as_bool().unwrap_or(false);
                    let step = match t.as_str() {
                        _ if i == 0 => Step::From(self.aim(x)),
                        "TargetMapAllTeamMember" => Step::Members,
                        "TargetMapEnemyTeamEntity" => Step::EnemyTeam,
                        "TargetMapTeamEntity" => Step::Team,
                        "TargetMapAllTeamMemberFromFirstEntity" if y["SelectEnemyTeam"] == true => {
                            steps.push(Step::EnemyTeam);
                            Step::Members
                        }
                        "TargetMapAllTeamMemberFromFirstEntity" => {
                            steps.push(Step::Team);
                            Step::Members
                        }
                        "TargetMapSummonedMinions" => Step::Minions,
                        "TargetMapSummoner" => Step::Summoner,
                        "TargetFetchActualOwner" => Step::Actual,
                        "TargetMapAdjoinEntity" => Step::Neighbours(match y["SideType"].as_str() {
                            Some("Left") => -1,
                            Some("Right") => 1,
                            _ => 0,
                        }),
                        "TargetFilter" => Step::Filter(self.test(&y["Predicate"]).into()),
                        "TargetFilterAliveState" if y["Mask"] == "Bit_Alive" => Step::AliveOnly,
                        "TargetFilterAliveState" => Step::AliveOrLimbo,
                        "TargetIndex" if y["IndexType"] == "First" => Step::First,
                        "TargetIndex" if y["IndexType"] == "Last" => Step::Last,
                        "TargetIndex" => Step::Index(self.val(&y["IndexValue"])),
                        "TargetTake" => Step::Take(self.val(&y["Count"])),
                        "TargetSortByFormation" => Step::SortLine(desc),
                        "TargetSortMonsterRank" => Step::SortRank(desc),
                        "TargetSortByProperty" => Step::SortStat(self.prop(y["PropertyType"].as_str().unwrap_or("")), desc),
                        "TargetMapSkillTarget" | "TargetMapSkillIndicatorTarget" => Step::SkillTargets,
                        "TargetMapAttackTargetList" => Step::AttackTargets,
                        "TargetMapDamageAttacker" => Step::Attacker,
                        "TargetFetchByTauntAndAggro" => Step::Aggro,
                        "TargetFetchAliveSourceEntity" => continue,
                        "TargetAliasModifier" => continue,
                        _ => {
                            let s = self.miss(&t);
                            return Aim::Unknown(s);
                        }
                    };
                    steps.push(step);
                }
                Aim::Seq(steps.into())
            }
            "TargetConcat" => Aim::Concat(a["Targets"].as_array().cloned().unwrap_or_default().iter().map(|x| self.aim(x)).collect()),
            "TargetFetchUniqueNameEntity" => {
                let n = a["UniqueName"].as_str().unwrap_or("").to_string();
                Aim::Unique(self.sym(&n))
            }
            "TargetFetchCaster" => Aim::Caster,
            "TargetFetchModifierOwner" => Aim::Owner,
            "TargetFetchParamEntity" => Aim::Param,
            "TargetFetchPassiveEntity" => Aim::ParamAt(1),
            "TargetFetchNextSkillCaster" => Aim::TurnActor,
            "TargetCompute" if a["ComputeType"] == "Minus" => {
                let l = &a["Targets"];
                Aim::Minus(self.aim(&l[0]).into(), self.aim(&l[1]).into())
            }
            // Le modèle reçoit ses cibles comme un événement reçoit les siennes.
            "TargetFetchParamEntityList" | "TargetFetchTemplateEntityList" => Aim::ParamList,
            "TargetFetchParamEntityByIndex" => Aim::ParamAt(a["Index"].as_u64().unwrap_or(0) as usize),
            "TargetFetchAbilityTarget" | "TargetFetchAbilityTargetLeader" | "TargetFetchProjectileHitEntity" => Aim::AbilityTarget,
            "TargetMapSkillTarget" | "TargetFetchAimAtTargetList" => Aim::SkillTargets,
            "TargetMapSkillSubTarget" => Aim::SubTargets,
            "TargetMapAttackTargetList" => Aim::AttackTargets,
            "TargetMapDamageAttacker" | "TargetFetchCurrentDamageAttacker" => Aim::Attacker,
            "TargetMapDamageDefender" | "TargetFetchCurrentDamageDefender" => Aim::Defender,
            "TargetFetchTeamEntity" if a["TeamType"] == "TeamDark" => Aim::Dark,
            "TargetFetchTeamEntity" => Aim::Light,
            "TargetFetchLevelEntity" => Aim::Level,
            "TargetFetchTurnOwnerEntity" => Aim::TurnOwner,
            "TargetFetchTurnActionEntity" => Aim::TurnActor,
            "TargetFetchSummonMonsters" => Aim::LastSummons,
            "TargetFetchAllUnselectable" => Aim::Unselectable,
            "TargetFetchByTauntAndAggro" => Aim::Taunt,
            "TargetFetchMainMonster" => Aim::MainMonster,
            "TargetFetchBattleEventEntityList" => Aim::Events,
            "TargetFetchNone" | "TargetFetchPartner" | "TargetFetchAidDefender"
            | "TargetFetchAidProtector" => Aim::None,
            "TargetQuery" if a["AliveStateMask"] == "Bit_Deathrattle" || a["EntityTypeMask"] == "BattleEvent" => Aim::None,
            "TargetQuery" => {
                let mut steps = vec![Step::From(match a["TeamTypeMask"].as_str() {
                    Some("TeamLight") => Aim::Light,
                    Some("TeamDark") => Aim::Dark,
                    _ => Aim::Concat([Aim::Light, Aim::Dark].into()),
                })];
                steps.push(Step::Members);
                match a["EntityTypeMask"].as_str() {
                    Some("Avatar") => steps.push(Step::NoServant),
                    Some("Servant") => steps.push(Step::Servants),
                    _ => {}
                }
                if !a["Predicate"].is_null() {
                    steps.push(Step::Filter(self.test(&a["Predicate"]).into()));
                }
                Aim::Seq(steps.into())
            }
            _ => {
                let s = self.miss(t);
                Aim::Unknown(s)
            }
        }
    }

    pub(in crate::combat::book) fn prop(&mut self, s: &str) -> Prop {
        if let Some(e) = s.strip_suffix("ResistanceDelta").and_then(element) {
            return Prop::Res(e);
        }
        Prop::Stat(match s {
            "AllDamageReduce" => return Prop::Reduce,
            "DirtyHPRatio" => return Prop::Dirty,
            "FatigueRatio" => return Prop::Fatigue,
            "BaseSpeed" => return Prop::BaseSpeed,
            "SpeedOverride" => return Prop::SpeedIs,
            "MaxHP" => return Prop::MaxHp,
            "CurrentHP" => return Prop::Hp,
            "NegativeHP" => return Prop::Debt,
            "Attack" => return Prop::Attack,
            "BaseAttack" => return Prop::BaseAttack,
            "Defence" => return Prop::Defence,
            "Speed" => return Prop::Speed,
            "CurrentStance" => return Prop::Stance,
            "MaxStance" => return Prop::MaxStance,
            "ActionDelay" => return Prop::Delay,
            "CurrentSP" => return Prop::Energy,
            "MaxSP" => return Prop::MaxEnergy,
            "CurrentSpecialSP" => return Prop::Gauge,
            "MaxSpecialSP" => return Prop::MaxGauge,
            "RallyHP" => return Prop::Rally,
            "FixedCriticalChance" => return Prop::CritIs,
            "AllDamageTypeTakenRatio" => Stat::Vuln,
            "AllDamageTypeAddedRatio" => Stat::Dmg,
            "AllDamageTypePenetrate" => Stat::Pen,
            "SpeedAddedRatio" => Stat::SpdP,
            "SpeedDelta" => Stat::Spd,
            "DefenceAddedRatio" => Stat::DefP,
            "DefenceDelta" => Stat::Def,
            "AttackAddedRatio" => Stat::AtkP,
            "AttackDelta" | "AttackConvert" => Stat::Atk,
            "HPAddedRatio" => Stat::HpP,
            "HPDelta" | "HPConvert" => Stat::Hp,
            "CriticalChanceBase" | "CriticalChance" => Stat::Cr,
            "CriticalDamageBase" | "CriticalDamage" => Stat::Cd,
            "SPRatioBase" | "SPRatio" => Stat::Err,
            "HealTakenRatio" => Stat::InHeal,
            "HealRatioBase" => Stat::Ohb,
            "StatusResistanceBase" | "StatusResistance" => Stat::Eres,
            "StatusProbabilityBase" | "StatusProbability" => Stat::Ehr,
            "BreakDamageAddedRatioBase" | "BreakDamageAddedRatio" => Stat::Be,
            "ElationDamageAddedRatioConvert" => Stat::ElaConv,
            "ElationDamageAddedRatioBase" | "ElationDamageAddedRatio" => Stat::Ela,
            "Level_FinalDamageAddedRatio" => Stat::Mult,
            "StanceBreakAddedRatio" => Stat::Wbe,
            _ => {
                let s = self.miss(&format!("propriété {s}"));
                return Prop::Other(s);
            }
        })
    }
}
