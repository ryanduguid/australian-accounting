// Copyright 2026 Ryan Duguid
// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional terms under AGPL-3.0 section 7(b): see NOTICE.

//! `cgt_crypto`: the capital gains and losses from crypto assets held in
//! parcels, worked as `cgt_parcels` works shares, with what the ATO's crypto
//! asset pages (read on 29 November 2026) add: a swap for another crypto asset
//! is a disposal whose capital proceeds are the market value of what is
//! received ('Crypto to crypto exchange or swap'; ITAA 1997 s 116-20(1)(b)) and
//! an acquisition at the market value of what is given (s 110-25(2)(b)); a lost
//! or stolen asset is CGT event C1 (s 104-20; 'Loss or theft of crypto
//! assets'); an original asset that no chain continues ends in CGT event C2,
//! and a new asset from a chain split has a nil cost base ('Crypto chain
//! splits'); staking rewards and airdrops have a cost base of their market
//! value when received, and staking rewards and airdrops for goods or services
//! are ordinary income then ('Staking rewards and airdrops'); and a personal
//! use asset's capital loss is disregarded (s 108-20(1)), as is its capital
//! gain where the first element of its cost base is $10,000 or less
//! (s 118-10(3)). The sections were read on the ATO's legal database on
//! 29 November 2026.

use super::input::{Fields, objects, read_picks};
use super::steps::total;
use super::*;

const KIND: &str = "cgt_crypto";

/// s 118-10(3): the most the first element of a personal use asset's cost
/// base can be for its capital gain to be disregarded.
const PERSONAL_USE_LIMIT: i64 = 10_000;

const PARCEL_DISCOUNT_GAINS: &str = "ITAA 1997 ss 104-10(4), 104-20(3) and 104-25(3), ss 115-5 to 115-25: the capital gains from CGT events A1, C1 and C2 in the year on crypto assets acquired at least 12 months before, the day acquired and the day of the event not counted, by an entity that can make a discount capital gain; a personal use asset's gain is left out where s 118-10(3) disregards it";
const PARCEL_OTHER_GAINS: &str = "ITAA 1997 ss 104-10(4), 104-20(3), 104-25(3) and 115-25(1): the capital gains from CGT events A1, C1 and C2 in the year on crypto assets that are not discount capital gains; a personal use asset's gain is left out where s 118-10(3) disregards it";
const PARCEL_LOSSES: &str = "ITAA 1997 ss 104-10(4), 104-20(3), 104-25(3) and 110-55(2): the capital losses from CGT events A1, C1 and C2 in the year on crypto assets, where the capital proceeds are less than the reduced cost base; a personal use asset's loss is left out (s 108-20(1))";
const ORDINARY_INCOME: &str = "The ATO's 'Staking rewards and airdrops' (last updated 19 August 2026): the money value of crypto assets received in the year as staking rewards, or as an airdrop in return for goods or services, is ordinary income when received; it is not a capital gain";

/// How a parcel was acquired, which sets its first element.
#[derive(Clone, Copy, PartialEq)]
enum How {
    Purchase,
    /// Received as ordinary income: a staking reward or an airdrop for goods
    /// or services.
    Income,
    /// Airdropped without being income.
    Airdrop,
    /// A new asset from a chain split, with a nil cost base.
    ChainSplit,
    /// Received in a swap, on the swap's day.
    Swap,
}

/// What `cgt_crypto` knows of a parcel beyond `cgt_parcels`'s facts.
struct Facts {
    how: How,
    first_element: Decimal,
    personal: bool,
    /// The disposal that gave it, for a parcel received in a swap.
    from_swap: Option<usize>,
}

#[derive(Clone, Copy, PartialEq)]
enum Event {
    Sale,
    Swap,
    Lost,
    Ended,
}

impl Event {
    fn text(self) -> &'static str {
        match self {
            Event::Sale => {
                "CGT event A1: a disposal for money, goods or services (ITAA 1997 s 104-10)"
            }
            Event::Swap => {
                "CGT event A1: a swap for another crypto asset; the capital proceeds are the market value of the crypto asset received, or of the one given where that cannot be valued (ITAA 1997 ss 104-10 and 116-20(1)(b); the ATO's 'Crypto to crypto exchange or swap')"
            }
            Event::Lost => {
                "CGT event C1: lost or stolen, at the first compensation or, with none, when the loss was discovered; the capital proceeds are the compensation (ITAA 1997 s 104-20; the ATO's 'Loss or theft of crypto assets')"
            }
            Event::Ended => {
                "CGT event C2: the original asset ended in a chain split that no chain continues (ITAA 1997 s 104-25; the ATO's 'Crypto chain splits')"
            }
        }
    }
}

fn how_of(f: &mut Fields) -> Result<How> {
    Ok(match f.text("how")?.as_str() {
        "purchase" => How::Purchase,
        "income" => How::Income,
        "airdrop" => How::Airdrop,
        "chain_split" => How::ChainSplit,
        _ => return f.invalid("how", "purchase, income, airdrop or chain_split"),
    })
}

/// A parcel's first element and its cost base without costs of owning.
fn costs(f: &mut Fields, how: How) -> Result<(Decimal, Decimal)> {
    let (key, optional) = match how {
        How::ChainSplit => return Ok((int(0), int(0))),
        How::Purchase | How::Swap => ("acquisition_cost", false),
        How::Income | How::Airdrop => ("market_value", true),
    };
    let first = f.amount(key, false)?;
    let base = first.add(&f.amount("incidental_costs", optional)?)?;
    Ok((first, base))
}

/// A parcel listed, or received in a swap made on `swapped_on`.
fn read_holding(
    what: String,
    fields: &Map<String, Value>,
    swapped_on: Option<i64>,
) -> Result<(Parcel, Facts)> {
    let mut f = Fields::new(what, fields);
    let id = f.text("parcel")?;
    let security = f.text("asset")?;
    let (acquired, how) = match swapped_on {
        Some(day) => (day, How::Swap),
        None => (f.date("acquired")?, how_of(&mut f)?),
    };
    let units = f.units("units")?;
    let (first_element, base) = costs(&mut f, how)?;
    let personal = match f.get("personal_use") {
        None => false,
        Some(Value::Bool(b)) => *b,
        Some(_) => return f.invalid("personal_use", "a JSON boolean"),
    };
    f.none_left()?;
    let parcel = Parcel {
        id,
        security,
        acquired,
        units,
        base,
        owning: int(0),
    };
    let facts = Facts {
        how,
        first_element,
        personal,
        from_swap: None,
    };
    Ok((parcel, facts))
}

/// A disposal, its event and, for a swap, the parcel it gives.
type Dealing = (Disposal, Event, Option<(Parcel, Facts)>);

fn read_dealing(n: usize, fields: &Map<String, Value>, selected: bool) -> Result<Dealing> {
    let mut f = Fields::new(format!("disposal {n}"), fields);
    let event = match f.text("event")?.as_str() {
        "sale" => Event::Sale,
        "swap" => Event::Swap,
        "lost_or_stolen" => Event::Lost,
        "chain_split_ended" => Event::Ended,
        _ => {
            return f.invalid("event", "sale, swap, lost_or_stolen or chain_split_ended");
        }
    };
    let security = f.text("asset")?;
    let date = f.date("date")?;
    let units = f.units("units")?;
    let proceeds = f.amount("capital_proceeds", false)?;
    let selling = f.amount("incidental_costs", false)?;
    let picks = if selected {
        Some(read_picks(&mut f)?)
    } else {
        None
    };
    let received = if event == Event::Swap {
        let Some(fields) = f.required("received")?.as_object() else {
            return f.invalid("received", "an object: the parcel of crypto received");
        };
        let (parcel, mut facts) =
            read_holding(format!("disposal {n}, received"), fields, Some(date))?;
        facts.from_swap = Some(n);
        Some((parcel, facts))
    } else {
        None
    };
    f.none_left()?;
    let disposal = Disposal {
        n,
        security,
        date,
        units,
        proceeds,
        selling,
        picks,
    };
    Ok((disposal, event, received))
}

/// A personal use asset's gain or loss that is disregarded, as (amount, why),
/// and the piece with it taken out.
fn personal_use(piece: &mut Piece, facts: &Facts) -> Result<Option<(Decimal, &'static str)>> {
    if !facts.personal {
        return Ok(None);
    }
    if !piece.loss.is_zero() {
        let loss = std::mem::replace(&mut piece.loss, int(0));
        return Ok(Some((
            loss,
            "capital loss disregarded: a personal use asset (ITAA 1997 s 108-20(1))",
        )));
    }
    if piece.gain.is_zero() || facts.first_element.gt(&int(PERSONAL_USE_LIMIT))? {
        return Ok(None);
    }
    let gain = std::mem::replace(&mut piece.gain, int(0));
    Ok(Some((
        gain,
        "capital gain disregarded: a personal use asset whose first cost base element is $10,000 or less (ITAA 1997 s 118-10(3))",
    )))
}

fn as_asset(mut row: Value) -> Value {
    let fields = row.as_object_mut().expect("a row");
    let security = fields.remove("security").expect("a security");
    fields.insert("asset".into(), security);
    row
}

/// The parcels, with those received in swaps, the disposals and their events.
type Read = (Vec<Parcel>, Vec<Facts>, Vec<Disposal>, Vec<Event>);

fn read_all(args: &CgtParcelsArgs, o: &Opening) -> Result<Read> {
    let (mut parcels, mut facts): (Vec<Parcel>, Vec<Facts>) = objects(args.parcels, "parcels")?
        .into_iter()
        .enumerate()
        .map(|(i, fields)| read_holding(format!("parcel {}", i + 1), fields, None))
        .collect::<Result<Vec<_>>>()?
        .into_iter()
        .unzip();
    let mut disposals = Vec::new();
    let mut events = Vec::new();
    for (i, fields) in objects(args.disposals, "disposals")?
        .into_iter()
        .enumerate()
    {
        let (disposal, event, received) = read_dealing(i + 1, fields, o.selected)?;
        if let Some((parcel, f)) = received {
            parcels.push(parcel);
            facts.push(f);
        }
        disposals.push(disposal);
        events.push(event);
    }
    check_parcels(&parcels, &o.year, o.last)?;
    check_disposals(&disposals, &o.year, o.last)?;
    Ok((parcels, facts, disposals, events))
}

/// A personal use gain or loss disregarded, as (amount, why).
type Disregarded = Option<(Decimal, &'static str)>;

/// Each piece's personal use gain or loss taken out, after refusing a piece
/// that takes a swap's units before the swap on the same day.
fn adjust(pieces: &mut [Piece], parcels: &[Parcel], facts: &[Facts]) -> Result<Vec<Disregarded>> {
    let mut disregarded = Vec::new();
    for piece in pieces {
        let i = parcels
            .iter()
            .position(|p| p.id == piece.parcel)
            .expect("a matched parcel");
        if let Some(swap) = facts[i].from_swap
            && piece.date == parcels[i].acquired
            && piece.disposal <= swap
        {
            return conflict(format!(
                "disposal {}: it takes units of parcel {}, which disposal {swap} receives in a swap on the same day; list the swap first.",
                piece.disposal, piece.parcel
            ));
        }
        disregarded.push(personal_use(piece, &facts[i])?);
    }
    Ok(disregarded)
}

/// `cgt_parcels`' steps with the crypto events' authorities, and the year's
/// ordinary income from parcels received as income.
fn crypto_steps(
    pieces: &[Piece],
    parcels: &[Parcel],
    facts: &[Facts],
    o: &Opening,
) -> Result<Vec<Step>> {
    let [numerator, denominator] = &o.fraction;
    let mut steps = amount_steps(pieces, &o.others, [numerator, denominator])?;
    for s in &mut steps {
        s.authority = match s.id.as_ref() {
            "parcel_discount_gains" | "discount_gains" => PARCEL_DISCOUNT_GAINS,
            "parcel_other_gains" | "other_gains" => PARCEL_OTHER_GAINS,
            "parcel_losses" | "capital_losses" => PARCEL_LOSSES,
            _ => s.authority,
        };
    }
    let income: Vec<&Decimal> = parcels
        .iter()
        .zip(facts)
        .filter(|(p, f)| f.how == How::Income && p.acquired >= o.first)
        .map(|(_, f)| &f.first_element)
        .collect();
    let (formula, sum) = total(&income)?;
    steps.push(step("ordinary_income", ORDINARY_INCOME, &formula, &[], sum));
    Ok(steps)
}

fn match_rows(
    pieces: &[Piece],
    disregarded: &[Disregarded],
    events: &[Event],
) -> Result<Vec<Value>> {
    let mut rows = Vec::new();
    for (piece, disregarded) in pieces.iter().zip(disregarded) {
        let mut row = as_asset(piece_row(piece)?);
        row["event"] = json!(events[piece.disposal - 1].text());
        row["personal_use"] = match disregarded {
            Some((amount, why)) => {
                json!({"disregarded": cents(amount.clone())?.to_string(), "why": why})
            }
            None => Value::Null,
        };
        rows.push(row);
    }
    Ok(rows)
}

/// The facts as the command passes them; see the README for each.
pub fn cgt_crypto(args: &CgtParcelsArgs) -> Result<Value> {
    let o = opening(args, KIND)?;
    let (parcels, facts, mut disposals, events) = read_all(args, &o)?;
    let matching = Matching {
        company: o.company,
        first: o.first,
        last: o.last,
    };
    let (steps, pieces, held, disregarded) = precise(|| {
        let (mut pieces, held) = matching.match_disposals(&parcels, &mut disposals)?;
        let disregarded = adjust(&mut pieces, &parcels, &facts)?;
        let steps = crypto_steps(&pieces, &parcels, &facts, &o)?;
        Ok((steps, pieces, held, disregarded))
    })?;
    let [numerator, denominator] = &o.fraction;
    let rates = vec![
        rate("discount_numerator", numerator),
        rate("discount_denominator", denominator),
    ];
    let mut out = derived_result(KIND, &o.year, steps, rates)?;
    out["matches"] = Value::Array(match_rows(&pieces, &disregarded, &events)?);
    out["holdings"] = Value::Array(
        holding_rows(&parcels, &held)?
            .into_iter()
            .map(as_asset)
            .collect(),
    );
    Ok(out)
}
