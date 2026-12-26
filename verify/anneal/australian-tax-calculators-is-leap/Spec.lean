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

/-- Mathematical proleptic Gregorian leap-year predicate over `Int`:
divisible by 4, except century years unless divisible by 400. -/
def isGregorianLeapYear (y : Int) : Bool :=
  (y % 4 == 0) && ((y % 100 != 0) || (y % 400 == 0))

def expectedReturn (y : BitVec 64) : TerminalOut :=
  .returned ⟨.bool (isGregorianLeapYear y.toInt), ⟨[]⟩⟩

def isLeapPost (p : Program) : Prop :=
  ∀ (y : BitVec 64),
    Behavior (entryProgForBody p 0) { args := [i64Val y] } (expectedReturn y)

def specs : Specs := ⟨fun _ _ => True, isLeapPost⟩

end Spec

end
