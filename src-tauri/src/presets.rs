//! French account presets: label, default asset class, regulatory ceiling, multi-holding support.

use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AccountKind {
    CompteCourant,
    LivretA,
    Ldds,
    Lep,
    LivretJeune,
    Pel,
    Cel,
    Pea,
    PeaPme,
    Cto,
    AssuranceVie,
    Per,
    Pee,
    Percol,
    Crypto,
    Autre,
}

pub const ASSET_CLASSES: [&str; 7] = [
    "liquidites",
    "epargne_reglementee",
    "actions",
    "fonds_euros",
    "immobilier",
    "crypto",
    "autre",
];

#[derive(Serialize)]
pub struct Preset {
    pub kind: AccountKind,
    pub label: &'static str,
    pub default_asset_class: &'static str,
    pub ceiling_cents: Option<i64>,
    pub multi_holding: bool,
    /// Investment account: « total versé » is tracked to split value into deposits and gains.
    pub tracks_deposits: bool,
}

use AccountKind::*;

impl AccountKind {
    pub const ALL: [AccountKind; 16] = [
        CompteCourant,
        LivretA,
        Ldds,
        Lep,
        LivretJeune,
        Pel,
        Cel,
        Pea,
        PeaPme,
        Cto,
        AssuranceVie,
        Per,
        Pee,
        Percol,
        Crypto,
        Autre,
    ];

    /// Key stored in the DB and sent over IPC (same as the serde name).
    pub fn key(self) -> &'static str {
        match self {
            CompteCourant => "compte_courant",
            LivretA => "livret_a",
            Ldds => "ldds",
            Lep => "lep",
            LivretJeune => "livret_jeune",
            Pel => "pel",
            Cel => "cel",
            Pea => "pea",
            PeaPme => "pea_pme",
            Cto => "cto",
            AssuranceVie => "assurance_vie",
            Per => "per",
            Pee => "pee",
            Percol => "percol",
            Crypto => "crypto",
            Autre => "autre",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.key() == s)
    }

    pub fn preset(self) -> Preset {
        // (label, default asset class, ceiling in euros, multi-holding)
        let (label, class, ceiling_eur, multi): (&str, &str, Option<i64>, bool) = match self {
            CompteCourant => ("Compte courant", "liquidites", None, false),
            LivretA => ("Livret A", "epargne_reglementee", Some(22_950), false),
            Ldds => ("LDDS", "epargne_reglementee", Some(12_000), false),
            Lep => ("LEP", "epargne_reglementee", Some(10_000), false),
            LivretJeune => ("Livret Jeune", "epargne_reglementee", Some(1_600), false),
            Pel => ("PEL", "epargne_reglementee", Some(61_200), false),
            Cel => ("CEL", "epargne_reglementee", Some(15_300), false),
            Pea => ("PEA", "actions", Some(150_000), true),
            // Combined PEA + PEA-PME ceiling, see calc::ceiling_fill.
            PeaPme => ("PEA-PME", "actions", Some(225_000), true),
            Cto => ("Compte-titres (CTO)", "actions", None, true),
            AssuranceVie => ("Assurance-vie", "fonds_euros", None, true),
            Per => ("PER", "actions", None, true),
            Pee => ("PEE", "actions", None, true),
            Percol => ("PERCOL", "actions", None, true),
            Crypto => ("Crypto", "crypto", None, false),
            Autre => ("Autre", "autre", None, false),
        };
        Preset {
            kind: self,
            label,
            default_asset_class: class,
            ceiling_cents: ceiling_eur.map(|e| e * 100),
            multi_holding: multi,
            tracks_deposits: matches!(
                self,
                Pea | PeaPme | Cto | AssuranceVie | Per | Pee | Percol | Crypto
            ),
        }
    }
}

pub fn all_presets() -> Vec<Preset> {
    AccountKind::ALL
        .into_iter()
        .map(AccountKind::preset)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_round_trip_and_match_serde() {
        for k in AccountKind::ALL {
            assert_eq!(AccountKind::parse(k.key()), Some(k));
            assert_eq!(serde_json::to_value(k).unwrap(), k.key());
            assert!(ASSET_CLASSES.contains(&k.preset().default_asset_class));
        }
        assert_eq!(LivretA.preset().ceiling_cents, Some(2_295_000));
    }
}
