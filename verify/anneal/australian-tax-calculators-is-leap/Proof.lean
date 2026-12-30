module
prelude
import Init.Data.BitVec.Lemmas
import Init.Data.Nat.Lemmas
import Init.Data.Int.Lemmas
import Init.Data.Int.DivMod.Lemmas
import Init.Omega
import Spec
public import Expected
import Anneal.InitLemmas
import Anneal.MirWp
import Anneal.MirWp.Scalars

namespace Proof

open Trusted.MirAst Trusted.MirSemantics Anneal.InitLemmas Anneal.MirWp

private theorem ofNat128_toNat_i64 (x : BitVec 64) :
    (BitVec.ofNat 128 x.toNat).toNat = x.toNat :=
  Nat.mod_eq_of_lt (Nat.lt_trans x.isLt (by decide))

private theorem i64_trunc (x : BitVec 64) :
    truncateBits .i64 (BitVec.ofNat 128 x.toNat) = BitVec.ofNat 128 x.toNat :=
  truncateBits_of_toNat_lt (by rw [ofNat128_toNat_i64]; exact x.isLt)

private theorem i64_checkVal (x : BitVec 64) :
    checkVal (Spec.i64Val x) (.int .i64 true) = true :=
  checkVal_int_iff.mpr ⟨BitVec.ofNat 128 x.toNat, rfl, i64_trunc x⟩

private theorem i64_validEntryArgs (y : BitVec 64) :
    ValidEntryArgs Captured.body_0 [Spec.i64Val y] := by
  unfold ValidEntryArgs
  change (checkVal (Spec.i64Val y) (.int .i64 true) && true) = true
  rw [i64_checkVal y]
  rfl

private theorem scalar_i64_of_checkVal (v : Val)
    (h : checkVal v (.int .i64 true) = true) :
    ∃ x : BitVec 64, v = Spec.i64Val x := by
  obtain ⟨bits, hEq, htrunc⟩ := checkVal_int_iff.mp h
  have hToNat : bits.toNat = Nat.mod bits.toNat (intWidthModulus .i64) := by
    rw [← toNat_truncateBits .i64 bits, htrunc]
  have hlt : bits.toNat < 18446744073709551616 := by
    rw [hToNat]; exact Nat.mod_lt _ (by decide)
  refine ⟨BitVec.ofNat 64 bits.toNat, ?_⟩
  rw [hEq]; unfold Spec.i64Val; congr 1; congr 1
  apply bitVec_eq_of_toNat_eq
  have h64 : (BitVec.ofNat 64 bits.toNat).toNat = bits.toNat := Nat.mod_eq_of_lt hlt
  rw [h64]
  exact (Nat.mod_eq_of_lt (Nat.lt_trans hlt (show 18446744073709551616 < Nat.pow 2 128 by decide))).symm

private theorem decodeScalar_i64Val (y : BitVec 64) :
    decodeScalar ⟨.i64, true, BitVec.ofNat 128 y.toNat⟩ = y.toInt := by
  have h128 : (BitVec.ofNat 128 y.toNat).toNat = y.toNat := ofNat128_toNat_i64 y
  rw [BitVec.toInt_eq_toNat_cond]
  cases Nat.lt_or_ge y.toNat (intWidthHalfModulus .i64) with
  | inl hlt =>
    rw [decodeScalar_signed_of_lt_half (by rw [h128]; exact hlt), h128]
    have hlt' : y.toNat < 9223372036854775808 := hlt
    split
    · rfl
    · omega
  | inr hge =>
    have hltMod : (BitVec.ofNat 128 y.toNat).toNat < intWidthModulus .i64 := by
      rw [h128]; exact y.isLt
    rw [decodeScalar_signed_of_ge_half (by rw [h128]; exact hge) hltMod, h128]
    have hge' : 9223372036854775808 ≤ y.toNat := hge
    have hy : y.toNat < 18446744073709551616 := y.isLt
    split
    · omega
    · rw [show intWidthModulus .i64 = 18446744073709551616 from rfl, Int.negSucc_eq]
      omega

private theorem decodeScalar_pos_const_i64 (d : Nat) (hd : d < 1000) :
    decodeScalar ⟨.i64, true, BitVec.ofNat 128 d⟩ = Int.ofNat d := by
  have h128 : (BitVec.ofNat 128 d).toNat = d :=
    Nat.mod_eq_of_lt (Nat.lt_trans hd (by decide))
  have hlt : (BitVec.ofNat 128 d).toNat < intWidthHalfModulus .i64 := by
    rw [h128, show intWidthHalfModulus .i64 = 9223372036854775808 from rfl]
    omega
  rw [decodeScalar_signed_of_lt_half hlt, h128]

private theorem decodeScalar_neg1_i64 :
    decodeScalar ⟨.i64, true, BitVec.ofNat 128 18446744073709551615⟩ = Int.negSucc 0 := by
  have h128 : (BitVec.ofNat 128 18446744073709551615).toNat = 18446744073709551615 :=
    Nat.mod_eq_of_lt (by decide)
  have hGe : intWidthHalfModulus .i64 ≤ (BitVec.ofNat 128 18446744073709551615).toNat := by
    rw [h128, show intWidthHalfModulus .i64 = 9223372036854775808 from rfl]
    omega
  have hLt : (BitVec.ofNat 128 18446744073709551615).toNat < intWidthModulus .i64 := by
    rw [h128, show intWidthModulus .i64 = 18446744073709551616 from rfl]
    omega
  rw [decodeScalar_signed_of_ge_half hGe hLt, h128,
      show intWidthModulus .i64 = 18446744073709551616 from rfl]

private theorem intTmod_bounds (a : Int) (d : Nat) (hd : 0 < d) :
    -(d : Int) < intTmod a (Int.ofNat d) ∧ intTmod a (Int.ofNat d) < (d : Int) := by
  cases a with
  | ofNat n =>
    change -(d : Int) < ((n % d : Nat) : Int) ∧ ((n % d : Nat) : Int) < (d : Int)
    have hm : n % d < d := Nat.mod_lt n hd
    omega
  | negSucc n =>
    change -(d : Int) < -(((n + 1) % d : Nat) : Int) ∧ -(((n + 1) % d : Nat) : Int) < (d : Int)
    have hm : (n + 1) % d < d := Nat.mod_lt (n + 1) hd
    omega

private theorem intTmod_eq_zero_iff_emod (a : Int) (d : Nat) :
    (intTmod a (Int.ofNat d) == 0) = (a % (Int.ofNat d) == 0) := by
  cases a with
  | ofNat n =>
    change (Int.ofNat (n % d) == 0) = (Int.ofNat n % Int.ofNat d == 0)
    have h : Int.ofNat n % Int.ofNat d = Int.ofNat (n % d) := rfl
    rw [h]
  | negSucc n =>
    change (Int.neg (Int.ofNat ((n + 1) % d)) == 0) = (Int.negSucc n % (d : Int) == 0)
    have h1 : (Int.neg (Int.ofNat ((n + 1) % d)) == 0) = ((n + 1) % d == 0) := by
      cases (n + 1) % d <;> rfl
    rw [h1]
    have hiff : (Int.negSucc n % (d : Int) = 0) ↔ ((n + 1) % d = 0) := by
      have hdiv : Int.negSucc n = -((n + 1 : Nat) : Int) := rfl
      rw [hdiv, ← Int.dvd_iff_emod_eq_zero, Int.dvd_neg, Int.dvd_iff_emod_eq_zero]
      change Int.ofNat ((n + 1) % d) = Int.ofNat 0 ↔ (n + 1) % d = 0
      exact ⟨Int.ofNat.inj, fun h => by rw [h]⟩
    cases hrem : (n + 1) % d with
    | zero =>
      have h2 : Int.negSucc n % (d : Int) = 0 := hiff.mpr hrem
      rw [h2]; rfl
    | succ k =>
      have h2 : Int.negSucc n % (d : Int) ≠ 0 := fun h0 => Nat.noConfusion (hrem.symm.trans (hiff.mp h0))
      rw [beq_false_of_ne h2]; rfl

private theorem decodeScalar_i64_of_toNat_sub (b : BitVec 128) (n : Nat) (hn : n + 1 < 1000)
    (hTo : b.toNat = intWidthModulus .i64 - (n + 1)) :
    decodeScalar ⟨.i64, true, b⟩ = Int.negSucc n := by
  have hGe : intWidthHalfModulus .i64 ≤ b.toNat := by
    rw [hTo]
    exact Nat.le_sub_of_add_le
      (Nat.le_trans (Nat.add_le_add_left (Nat.le_of_lt hn) _) (by decide))
  have hLt : b.toNat < intWidthModulus .i64 := by
    rw [hTo]
    exact Nat.sub_lt (intWidth_modulus_pos .i64) (Nat.succ_pos n)
  rw [decodeScalar_signed_of_ge_half hGe hLt, hTo]
  congr 1
  have hSub : intWidthModulus .i64 - (intWidthModulus .i64 - (n + 1)) = n + 1 :=
    Nat.sub_sub_self (Nat.le_trans (Nat.le_of_lt hn) (by decide))
  rw [hSub]
  exact Nat.add_sub_cancel n 1

private theorem decodeScalar_truncate_i64_small (r : Int) (hlo : -1000 < r) (hhi : r < 1000) :
    decodeScalar ⟨.i64, true, truncateBits .i64 (bvOfInt 128 r)⟩ = r := by
  cases r with
  | ofNat n =>
    change (n : Int) < 1000 at hhi
    have hn : n < 1000 := by omega
    have hTo : (truncateBits .i64 (bvOfInt 128 (Int.ofNat n))).toNat = n := by
      rw [truncateBits_bvOfInt_ofNat_toNat .i64 n,
          nat_mod_eq_of_lt (Nat.lt_trans hn (by decide))]
    have hLt : (truncateBits .i64 (bvOfInt 128 (Int.ofNat n))).toNat < intWidthHalfModulus .i64 := by
      rw [hTo]; exact Nat.lt_trans hn (by decide)
    rw [decodeScalar_signed_of_lt_half hLt, hTo]
  | negSucc n =>
    rw [Int.negSucc_eq] at hlo
    have hn : n + 1 < 1000 := by omega
    have hTo : (truncateBits .i64 (bvOfInt 128 (Int.negSucc n))).toNat =
        intWidthModulus .i64 - (n + 1) := by
      rw [truncateBits_bvOfInt_negSucc_toNat .i64 n,
          nat_mod_eq_of_lt (Nat.lt_trans (Nat.lt_of_succ_lt hn) (by decide))]
    exact decodeScalar_i64_of_toNat_sub _ n hn hTo

private theorem evalBinOp_rem_i64_pos (y : BitVec 64) (d : Nat) (hd1 : 0 < d) (hd2 : d < 1000) :
    ∃ sv : ScalarVal,
      evalBinOp .rem (Spec.i64Val y) (.scalar ⟨.i64, true, BitVec.ofNat 128 d⟩) = .ok (.scalar sv) ∧
      sv.width = .i64 ∧ sv.signed = true ∧
      checkVal (.scalar sv) (.int .i64 true) = true ∧
      decodeScalar sv = intTmod y.toInt (Int.ofNat d) := by
  let r := intTmod y.toInt (Int.ofNat d)
  let bits := truncateBits .i64 (bvOfInt 128 r)
  let sv : ScalarVal := ⟨.i64, true, bits⟩
  have ⟨hlo, hhi⟩ := intTmod_bounds y.toInt d hd1
  have hdec : decodeScalar sv = r := decodeScalar_truncate_i64_small r (by omega) (by omega)
  have hchk : checkVal (.scalar sv) (.int .i64 true) = true :=
    checkVal_int_iff.mpr ⟨bits, rfl, truncateBits_idem .i64 _⟩
  refine ⟨sv, ?_, rfl, rfl, hchk, hdec⟩
  unfold evalBinOp evalArithOp
  dsimp only [BinOp.isShift, IntWidth.beq, Spec.i64Val]
  rw [decodeScalar_i64Val y, decodeScalar_pos_const_i64 d hd2]
  have hd0 : (Int.ofNat d == 0) = false := beq_false_of_ne (by change (d : Int) ≠ 0; omega)
  have hdm1 : (Int.ofNat d == Neg.neg 1) = false := beq_false_of_ne (by change (d : Int) ≠ -1; omega)
  rw [hd0, hdm1]
  dsimp only [Bool.and_false, Bool.false_and, BinOp.isUnchecked, BinOp.isOverflowing]
  rw [truncateScalar_signed_eq .i64 r]
  simp only [Bool.and_false, Bool.and_true, Bool.not_true, beq_self_eq_true, ↓reduceIte]
  rfl

private theorem evalBinOp_eq_zero_i64 (sv : ScalarVal) (hw : sv.width = .i64) (hs : sv.signed = true) :
    evalBinOp .eq (.scalar sv) (.scalar ⟨.i64, true, BitVec.ofNat 128 0⟩) =
      .ok (.bool (decodeScalar sv == 0)) := by
  cases sv with
  | mk w s bits =>
    dsimp only at hw hs; subst hw; subst hs
    rw [(evalBinOp_cmp_eq .i64 true bits (BitVec.ofNat 128 0)).1, decodeScalar_pos_const_i64 0 (by decide)]
    rfl

private theorem evalBinOp_ne_zero_i64 (sv : ScalarVal) (hw : sv.width = .i64) (hs : sv.signed = true) :
    evalBinOp .ne (.scalar sv) (.scalar ⟨.i64, true, BitVec.ofNat 128 0⟩) =
      .ok (.bool (decodeScalar sv != 0)) := by
  cases sv with
  | mk w s bits =>
    dsimp only at hw hs; subst hw; subst hs
    rw [(evalBinOp_cmp_eq .i64 true bits (BitVec.ofNat 128 0)).2.1, decodeScalar_pos_const_i64 0 (by decide)]
    rfl

private theorem evalBinOp_eq_pos_zero (d : Nat) (hd1 : 0 < d) (hd2 : d < 1000) :
    evalBinOp .eq (.scalar ⟨.i64, true, BitVec.ofNat 128 d⟩)
      (.scalar ⟨.i64, true, BitVec.ofNat 128 0⟩) = .ok (.bool false) := by
  rw [(evalBinOp_cmp_eq .i64 true (BitVec.ofNat 128 d) (BitVec.ofNat 128 0)).1,
      decodeScalar_pos_const_i64 d hd2, decodeScalar_pos_const_i64 0 (by decide)]
  have hne : (Int.ofNat d == Int.ofNat 0) = false := beq_false_of_ne (by change (d : Int) ≠ 0; omega)
  rw [hne]

private theorem evalBinOp_eq_pos_neg1 (d : Nat) (hd : d < 1000) :
    evalBinOp .eq (.scalar ⟨.i64, true, BitVec.ofNat 128 d⟩)
      (.scalar ⟨.i64, true, BitVec.ofNat 128 18446744073709551615⟩) = .ok (.bool false) := by
  rw [(evalBinOp_cmp_eq .i64 true (BitVec.ofNat 128 d) (BitVec.ofNat 128 18446744073709551615)).1,
      decodeScalar_pos_const_i64 d hd, decodeScalar_neg1_i64]
  rfl

private theorem evalBinOp_eq_i64_min (y : BitVec 64) :
    ∃ b : Bool,
      evalBinOp .eq (Spec.i64Val y) (.scalar ⟨.i64, true, BitVec.ofNat 128 9223372036854775808⟩) =
        .ok (.bool b) :=
  ⟨_, (evalBinOp_cmp_eq .i64 true (BitVec.ofNat 128 y.toNat) (BitVec.ofNat 128 9223372036854775808)).1⟩

private theorem evalBinOp_bitAnd_false (b : Bool) :
    evalBinOp .bitAnd (.bool false) (.bool b) = .ok (.bool false) := by
  cases b <;> rfl

private theorem evalRvalue_binaryOp_ok {bodyLocals : List MirTy}
    {l l1 l2 : List LocalSlot} {m m1 m2 : MemoryState} {ty : MirTy}
    {op : BinOp} {lhs rhs : Operand} {v1 v2 v : Val}
    (h1 : evalPrimitiveOperand bodyLocals l m lhs = .ok (v1, l1, m1))
    (h2 : evalPrimitiveOperand bodyLocals l1 m1 rhs = .ok (v2, l2, m2))
    (hOp : evalBinOp op v1 v2 = .ok v) :
    evalRvalue bodyLocals l m ty (.binaryOp op lhs rhs) = .ok (v, l2, m2) := by
  unfold evalRvalue
  dsimp only
  rw [h1]
  dsimp only
  rw [h2]
  dsimp only
  rw [hOp]

private theorem step_assign_imm {b i : Nat} {l l1 l2 : List LocalSlot}
    {bb : BasicBlock} {dst : Place} {rv : Rvalue} {dstTy : MirTy} {v : Val} {old : Option Val}
    (hBB : Trusted.MirSemantics.getElem? Captured.body_0.basicBlocks b = some bb)
    (hStmt : Trusted.MirSemantics.getElem? bb.statements i = some (.assign dst rv))
    (hProj : dst.projection.isEmpty = true)
    (hDstTy : Trusted.MirSemantics.getElem? Captured.body_0.locals dst.localId = some dstTy)
    (hRval : evalRvalue Captured.body_0.locals l entryMemory dstTy rv = .ok (v, l1, entryMemory))
    (hChk : checkVal v dstTy = true)
    (hOld : Trusted.MirSemantics.getElem? l1 dst.localId = some (.immediate old))
    (hSet : Trusted.MirSemantics.setElem? l1 dst.localId (.immediate (some v)) = some l2) :
    evalStep (bodyProg Captured.body_0) 0 (mkState b i l) = .step (mkState b (i + 1) l2) := by
  unfold evalStep activeFrameBody mkState
  dsimp only [bodyProg, Trusted.MirSemantics.getElem?]
  rw [hBB]
  dsimp only
  rw [hStmt]
  dsimp only [evalStatement, attachCallers]
  rw [hProj]
  simp only [Bool.not_true, Bool.false_eq_true, ↓reduceIte]
  rw [hDstTy]
  dsimp only
  rw [hRval]
  dsimp only [writePlace]
  rw [hChk]
  simp only [Bool.not_true, Bool.false_eq_true, ↓reduceIte]
  rw [hOld]
  dsimp only
  rw [hSet]

private theorem mod400_false_of_mod4_false (y : Int) (h : (y % 4 == 0) = false) :
    (y % 400 == 0) = false := by
  have hne4 : y % 4 ≠ 0 := by
    intro h0; rw [h0] at h; cases h
  apply beq_false_of_ne
  intro h400
  exact hne4 (by omega)

private abbrev initSlots (y : BitVec 64) : List LocalSlot :=
  [.immediate none, .immediate (some (Spec.i64Val y)),
   .dead, .dead, .dead,
   .immediate none, .immediate none, .immediate none, .immediate none,
   .dead, .dead, .dead,
   .immediate none, .immediate none, .immediate none, .immediate none,
   .dead, .dead,
   .immediate none, .immediate none, .immediate none, .immediate none]

private theorem finish_bb12 (y : BitVec 64)
    (retB : Bool) (hRetEq : retB = Spec.isGregorianLeapYear y.toInt)
    (s9 : LocalSlot) (hS9 : s9 = .dead ∨ s9 = .immediate none) :
    let u : LocalSlot := .immediate none
    let sy : LocalSlot := .immediate (some (Spec.i64Val y))
    let d : LocalSlot := .dead
    Executes Captured.body_0
      (mkState 12 0
        [.immediate (some (.bool retB)), sy, u, d, d, u, u, u, u, s9, d, d, u, u, u, u, d, d, u, u, u, u])
      (.bool (Spec.isGregorianLeapYear y.toInt)) := by
  dsimp only
  subst hRetEq
  rcases hS9 with rfl | rfl
  · apply Executes.next rfl
    apply Executes.next rfl
    exact Executes.ret rfl
  · apply Executes.next rfl
    apply Executes.next rfl
    exact Executes.ret rfl

private theorem run_mod400 (y : BitVec 64) (s9 : LocalSlot)
    (hS9 : s9 = .dead ∨ s9 = .immediate none)
    (hSpec : (y.toInt % 400 == 0) = Spec.isGregorianLeapYear y.toInt) :
    let u : LocalSlot := .immediate none
    let sy : LocalSlot := .immediate (some (Spec.i64Val y))
    let d : LocalSlot := .dead
    Executes Captured.body_0
      (mkState 9 0
        [u, sy, u, d, d, u, u, u, u, s9, d, d, u, u, u, u, d, d, u, u, u, u])
      (.bool (Spec.isGregorianLeapYear y.toInt)) := by
  dsimp only
  obtain ⟨bMin, hMinEq⟩ := evalBinOp_eq_i64_min y
  obtain ⟨sv400, hRem400, hW400, hS400, hChk400, hDec400⟩ := evalBinOp_rem_i64_pos y 400 (by decide) (by decide)
  have hEq400 : evalBinOp .eq (.scalar sv400) (.scalar ⟨.i64, true, BitVec.ofNat 128 0⟩) =
      .ok (.bool (y.toInt % 400 == 0)) := by
    rw [evalBinOp_eq_zero_i64 sv400 hW400 hS400, hDec400, intTmod_eq_zero_iff_emod y.toInt 400]
    rfl
  apply Executes.next rfl
  apply Executes.next rfl
  apply Executes.next (step_assign_imm rfl rfl rfl rfl rfl (i64_checkVal y) rfl rfl)
  apply Executes.next (step_assign_imm rfl rfl rfl rfl (evalRvalue_binaryOp_ok rfl rfl (evalBinOp_eq_pos_zero 400 (by decide) (by decide))) rfl rfl rfl)
  apply Executes.next rfl
  apply Executes.next (step_assign_imm rfl rfl rfl rfl (evalRvalue_binaryOp_ok rfl rfl (evalBinOp_eq_pos_neg1 400 (by decide))) rfl rfl rfl)
  apply Executes.next (step_assign_imm rfl rfl rfl rfl (evalRvalue_binaryOp_ok rfl rfl hMinEq) rfl rfl rfl)
  apply Executes.next (step_assign_imm rfl rfl rfl rfl (evalRvalue_binaryOp_ok rfl rfl (evalBinOp_bitAnd_false bMin)) rfl rfl rfl)
  apply Executes.next rfl
  apply Executes.next (step_assign_imm rfl rfl rfl rfl (evalRvalue_binaryOp_ok rfl rfl hRem400) hChk400 rfl rfl)
  apply Executes.next rfl
  apply Executes.next (step_assign_imm rfl rfl rfl rfl (evalRvalue_binaryOp_ok rfl rfl hEq400) rfl rfl rfl)
  apply Executes.next rfl
  apply Executes.next rfl
  exact finish_bb12 y (y.toInt % 400 == 0) hSpec s9 hS9

private theorem run_mod100 (y : BitVec 64)
    (hb4 : (y.toInt % 4 == 0) = true) :
    let u : LocalSlot := .immediate none
    let sy : LocalSlot := .immediate (some (Spec.i64Val y))
    let d : LocalSlot := .dead
    Executes Captured.body_0
      (mkState 3 0
        [u, sy, u, u, d, u, u, u, u, d, d, d, u, u, u, u, d, d, u, u, u, u])
      (.bool (Spec.isGregorianLeapYear y.toInt)) := by
  dsimp only
  obtain ⟨bMin, hMinEq⟩ := evalBinOp_eq_i64_min y
  obtain ⟨sv100, hRem100, hW100, hS100, hChk100, hDec100⟩ := evalBinOp_rem_i64_pos y 100 (by decide) (by decide)
  have hNe100 : evalBinOp .ne (.scalar sv100) (.scalar ⟨.i64, true, BitVec.ofNat 128 0⟩) =
      .ok (.bool (y.toInt % 100 != 0)) := by
    rw [evalBinOp_ne_zero_i64 sv100 hW100 hS100, hDec100]
    change Except.ok (Val.bool (!(intTmod y.toInt (Int.ofNat 100) == 0))) = Except.ok (Val.bool (!(y.toInt % 100 == 0)))
    rw [intTmod_eq_zero_iff_emod y.toInt 100]
    rfl
  apply Executes.next rfl
  apply Executes.next rfl
  apply Executes.next rfl
  apply Executes.next rfl
  apply Executes.next (step_assign_imm rfl rfl rfl rfl rfl (i64_checkVal y) rfl rfl)
  apply Executes.next (step_assign_imm rfl rfl rfl rfl (evalRvalue_binaryOp_ok rfl rfl (evalBinOp_eq_pos_zero 100 (by decide) (by decide))) rfl rfl rfl)
  apply Executes.next rfl
  apply Executes.next (step_assign_imm rfl rfl rfl rfl (evalRvalue_binaryOp_ok rfl rfl (evalBinOp_eq_pos_neg1 100 (by decide))) rfl rfl rfl)
  apply Executes.next (step_assign_imm rfl rfl rfl rfl (evalRvalue_binaryOp_ok rfl rfl hMinEq) rfl rfl rfl)
  apply Executes.next (step_assign_imm rfl rfl rfl rfl (evalRvalue_binaryOp_ok rfl rfl (evalBinOp_bitAnd_false bMin)) rfl rfl rfl)
  apply Executes.next rfl
  apply Executes.next (step_assign_imm rfl rfl rfl rfl (evalRvalue_binaryOp_ok rfl rfl hRem100) hChk100 rfl rfl)
  apply Executes.next rfl
  apply Executes.next (step_assign_imm rfl rfl rfl rfl (evalRvalue_binaryOp_ok rfl rfl hNe100) rfl rfl rfl)
  cases hb100 : (y.toInt % 100 != 0) with
  | true =>
    apply Executes.next rfl
    apply Executes.next rfl
    apply Executes.next rfl
    apply Executes.next rfl
    have hSpec : true = Spec.isGregorianLeapYear y.toInt := by
      simp [Spec.isGregorianLeapYear, hb4, hb100]
    exact finish_bb12 y true hSpec (.immediate none) (Or.inr rfl)
  | false =>
    apply Executes.next rfl
    apply Executes.next rfl
    apply Executes.next rfl
    have hSpec : (y.toInt % 400 == 0) = Spec.isGregorianLeapYear y.toInt := by
      simp [Spec.isGregorianLeapYear, hb4, hb100]
    exact run_mod400 y (.immediate none) (Or.inr rfl) hSpec

private theorem is_leap_exec (y : BitVec 64) :
    Executes Captured.body_0 (mkState 0 0 (initSlots y))
      (.bool (Spec.isGregorianLeapYear y.toInt)) := by
  obtain ⟨bMin, hMinEq⟩ := evalBinOp_eq_i64_min y
  obtain ⟨sv4, hRem4, hW4, hS4, hChk4, hDec4⟩ := evalBinOp_rem_i64_pos y 4 (by decide) (by decide)
  have hEq4 : evalBinOp .eq (.scalar sv4) (.scalar ⟨.i64, true, BitVec.ofNat 128 0⟩) =
      .ok (.bool (y.toInt % 4 == 0)) := by
    rw [evalBinOp_eq_zero_i64 sv4 hW4 hS4, hDec4, intTmod_eq_zero_iff_emod y.toInt 4]
    rfl
  apply Executes.next rfl
  apply Executes.next rfl
  apply Executes.next rfl
  apply Executes.next (step_assign_imm rfl rfl rfl rfl rfl (i64_checkVal y) rfl rfl)
  apply Executes.next (step_assign_imm rfl rfl rfl rfl (evalRvalue_binaryOp_ok rfl rfl (evalBinOp_eq_pos_zero 4 (by decide) (by decide))) rfl rfl rfl)
  apply Executes.next rfl
  apply Executes.next (step_assign_imm rfl rfl rfl rfl (evalRvalue_binaryOp_ok rfl rfl (evalBinOp_eq_pos_neg1 4 (by decide))) rfl rfl rfl)
  apply Executes.next (step_assign_imm rfl rfl rfl rfl (evalRvalue_binaryOp_ok rfl rfl hMinEq) rfl rfl rfl)
  apply Executes.next (step_assign_imm rfl rfl rfl rfl (evalRvalue_binaryOp_ok rfl rfl (evalBinOp_bitAnd_false bMin)) rfl rfl rfl)
  apply Executes.next rfl
  apply Executes.next (step_assign_imm rfl rfl rfl rfl (evalRvalue_binaryOp_ok rfl rfl hRem4) hChk4 rfl rfl)
  apply Executes.next rfl
  apply Executes.next (step_assign_imm rfl rfl rfl rfl (evalRvalue_binaryOp_ok rfl rfl hEq4) rfl rfl rfl)
  cases hb4 : (y.toInt % 4 == 0) with
  | true =>
    apply Executes.next rfl
    exact run_mod100 y hb4
  | false =>
    apply Executes.next rfl
    apply Executes.next rfl
    apply Executes.next rfl
    have h400 : (y.toInt % 400 == 0) = false := mod400_false_of_mod4_false y.toInt hb4
    have hSpec : (y.toInt % 400 == 0) = Spec.isGregorianLeapYear y.toInt := by
      simp [Spec.isGregorianLeapYear, hb4, h400]
    exact run_mod400 y .dead (Or.inl rfl) hSpec

private theorem is_leap_safe_and_returns (y : BitVec 64) :
    Safe Captured.body_0 [Spec.i64Val y] ∧
    Returns Captured.body_0 [Spec.i64Val y] (.bool (Spec.isGregorianLeapYear y.toInt)) :=
  executes_of_entryLocals rfl (is_leap_exec y)

public theorem verify : Expected.claim := by
  refine ⟨rfl, rfl, rfl, rfl, rfl, rfl, ?_, ?_⟩
  · intro defId body hFound
    cases defId with
    | zero =>
      have hEq : Captured.body_0 = body := Option.some.inj hFound
      subst hEq
      refine bodyVerified_of_safe hFound rfl (fun args hArgs _ => ?_)
      cases args with
      | nil => cases hArgs
      | cons v0 rest =>
        cases rest with
        | nil =>
          change (checkVal v0 (.int .i64 true) && true) = true at hArgs
          cases hv0 : checkVal v0 (.int .i64 true) with
          | false => rw [hv0] at hArgs; cases hArgs
          | true =>
            obtain ⟨y, rfl⟩ := scalar_i64_of_checkVal v0 hv0
            exact (is_leap_safe_and_returns y).1
        | cons _ _ =>
          change (checkVal v0 (.int .i64 true) && false) = true at hArgs
          cases hv0 : checkVal v0 (.int .i64 true) <;> (rw [hv0] at hArgs; cases hArgs)
    | succ _ => cases hFound
  · intro y
    exact behavior_of_returns rfl rfl (i64_validEntryArgs y) (is_leap_safe_and_returns y).2

end Proof
