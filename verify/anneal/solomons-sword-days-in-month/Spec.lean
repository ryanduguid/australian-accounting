module
prelude
public import Init.Data.BitVec.Basic
public import Init.Data.Int.DivMod.Basic
public import Trusted.MirSemantics

@[expose] public section

namespace Spec

open Trusted.MirAst Trusted.MirSemantics

def i64Val (y : BitVec 64) : Val :=
  .scalar ⟨.i64, true, BitVec.ofNat 128 y.toNat⟩

def u32Val (m : BitVec 32) : Val :=
  .scalar ⟨.i32, false, BitVec.ofNat 128 m.toNat⟩

/-- Mathematical Gregorian leap-year predicate over `Int`: divisible by 4,
except century years unless divisible by 400. -/
def isGregorianLeapYear (y : Int) : Bool :=
  (y % 4 == 0) && ((y % 100 != 0) || (y % 400 == 0))

/-- Exact Gregorian calendar month length, or `0` for out-of-range months. -/
def expectedDaysNat (y : Int) (m : Nat) : Nat :=
  if m == 1 || m == 3 || m == 5 || m == 7 || m == 8 || m == 10 || m == 12 then 31
  else if m == 4 || m == 6 || m == 9 || m == 11 then 30
  else if m == 2 then
    if isGregorianLeapYear y then 29 else 28
  else 0

def expectedReturn (y : BitVec 64) (m : BitVec 32) (cm : CallerMemory) : TerminalOut :=
  .returned ⟨u32Val (BitVec.ofNat 32 (expectedDaysNat y.toInt m.toNat)), cm⟩

def daysInMonthPost (p : Program) : Prop :=
  match Trusted.MirSemantics.getElem? p.bodies 0 with
  | none => False
  | some body =>
    ∀ (y : BitVec 64) (m : BitVec 32) (cm : CallerMemory),
      let q : Query := { args := [i64Val y, u32Val m], callerMem := cm }
      ValidEntryArgsV2 body q →
      BehaviorV2 (entryProgForBody p 0) q (expectedReturn y m cm)

def specs : SpecsV2 := ⟨fun _ _ => True, daysInMonthPost⟩

end Spec

end
