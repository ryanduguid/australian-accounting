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
import Anneal.MirWp.V2ReturnMem
import Anneal.MirWp.V2StepShield

namespace Proof

open Trusted.MirAst Trusted.MirSemantics Anneal.InitLemmas Anneal.MirWp

private noncomputable abbrev prog0 : Program := entryProgForBody Captured.program 0

private theorem hBody0 : Trusted.MirSemantics.getElem? prog0.bodies 0 = some Captured.body_0 := rfl

private theorem ofNat128_toNat_u32 (x : BitVec 32) :
    (BitVec.ofNat 128 x.toNat).toNat = x.toNat :=
  Nat.mod_eq_of_lt (Nat.lt_trans x.isLt (by decide))

private theorem ofNat128_toNat_i64 (x : BitVec 64) :
    (BitVec.ofNat 128 x.toNat).toNat = x.toNat :=
  Nat.mod_eq_of_lt (Nat.lt_trans x.isLt (by decide))

private theorem u32_trunc (x : BitVec 32) :
    truncateBits .i32 (BitVec.ofNat 128 x.toNat) = BitVec.ofNat 128 x.toNat :=
  truncateBits_of_toNat_lt (by rw [ofNat128_toNat_u32]; exact x.isLt)

private theorem i64_trunc (x : BitVec 64) :
    truncateBits .i64 (BitVec.ofNat 128 x.toNat) = BitVec.ofNat 128 x.toNat :=
  truncateBits_of_toNat_lt (by rw [ofNat128_toNat_i64]; exact x.isLt)

private theorem i64_checkValV2 (x : BitVec 64) :
    checkValV2 (Spec.i64Val x) (.int .i64 true) = true := by
  unfold checkValV2
  exact checkVal_int_iff.mpr ⟨BitVec.ofNat 128 x.toNat, rfl, i64_trunc x⟩

private theorem scalar_i64_of_checkValV2 (v : Val)
    (h : checkValV2 v (.int .i64 true) = true) :
    ∃ x : BitVec 64, v = Spec.i64Val x := by
  cases v with
  | scalar sv =>
    change checkVal (.scalar sv) (.int .i64 true) = true at h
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
  | _ => simp [checkValV2] at h

private theorem scalar_u32_of_checkValV2 (v : Val)
    (h : checkValV2 v (.int .i32 false) = true) :
    ∃ x : BitVec 32, v = Spec.u32Val x := by
  cases v with
  | scalar sv =>
    change checkVal (.scalar sv) (.int .i32 false) = true at h
    obtain ⟨bits, hEq, htrunc⟩ := checkVal_int_iff.mp h
    have hToNat : bits.toNat = Nat.mod bits.toNat (intWidthModulus .i32) := by
      rw [← toNat_truncateBits .i32 bits, htrunc]
    have hlt : bits.toNat < 4294967296 := by
      rw [hToNat]; exact Nat.mod_lt _ (by decide)
    refine ⟨BitVec.ofNat 32 bits.toNat, ?_⟩
    rw [hEq]; unfold Spec.u32Val; congr 1; congr 1
    apply bitVec_eq_of_toNat_eq
    have h32 : (BitVec.ofNat 32 bits.toNat).toNat = bits.toNat := Nat.mod_eq_of_lt hlt
    rw [h32]
    exact (Nat.mod_eq_of_lt (Nat.lt_trans hlt (show 4294967296 < Nat.pow 2 128 by decide))).symm
  | _ => simp [checkValV2] at h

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
      checkValV2 (.scalar sv) (.int .i64 true) = true ∧
      decodeScalar sv = intTmod y.toInt (Int.ofNat d) := by
  let r := intTmod y.toInt (Int.ofNat d)
  let bits := truncateBits .i64 (bvOfInt 128 r)
  let sv : ScalarVal := ⟨.i64, true, bits⟩
  have ⟨hlo, hhi⟩ := intTmod_bounds y.toInt d hd1
  have hdec : decodeScalar sv = r := decodeScalar_truncate_i64_small r (by omega) (by omega)
  have hchk : checkValV2 (.scalar sv) (.int .i64 true) = true := by
    unfold checkValV2
    exact checkVal_int_iff.mpr ⟨bits, rfl, truncateBits_idem .i64 _⟩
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

private theorem evalRvalueV2_binaryOp_ok {bodyLocals : List MirTy}
    {l l1 l2 : List LocalSlot} {m m1 m2 : MemoryState} {ty : MirTy}
    {op : BinOp} {lhs rhs : Operand} {v1 v2 v : Val} {vt : List VTableDesc}
    (h1 : evalPrimitiveOperandV2 bodyLocals l m lhs = .ok (v1, l1, m1))
    (h2 : evalPrimitiveOperandV2 bodyLocals l1 m1 rhs = .ok (v2, l2, m2))
    (hOp : evalBinOp op v1 v2 = .ok v)
    (hNotOffset : (match op with | .offset => false | _ => true) = true := by rfl) :
    evalRvalueV2 bodyLocals l m ty (.binaryOp op lhs rhs) vt = .ok (v, l2, m2) := by
  cases op with
  | offset => cases hNotOffset
  | _ =>
    unfold evalRvalueV2
    dsimp only
    rw [h1]
    dsimp only
    rw [h2]
    dsimp only
    rw [hOp]

private theorem step_assert_bool {p : Program} {body : Body} {bb : BasicBlock}
    {defId : DefId} {b i : Nat} {l l1 : List LocalSlot}
    {cm : CallerMemory} {m : MemoryState} {cond : Operand} {expected : Bool}
    {msg : AssertKind} {target : BasicBlockId} {unwind : UnwindAction}
    (hBody : Trusted.MirSemantics.getElem? p.bodies defId = some body)
    (hBB : Trusted.MirSemantics.getElem? body.basicBlocks b = some bb)
    (hStmt : Trusted.MirSemantics.getElem? bb.statements i = none)
    (hEnd : Nat.beq i bb.statements.length = true)
    (hTerm : bb.terminator = .assert cond expected msg target unwind)
    (hOp : evalPrimitiveOperandV2 body.locals l m cond = .ok (.bool expected, l1, m)) :
    evalStepV2 p (stateV2 (frameV2 defId b i l) cm m) =
      .step (stateV2 (frameV2 defId target 0 l1) cm m) := by
  rw [evalStepV2_term hBody hBB hStmt hEnd (by rw [hTerm]; rfl)]
  unfold evalTerminatorV2; rw [hTerm]; dsimp only; rw [hOp]; dsimp only
  cases expected <;> rfl

private theorem step_switchInt_bool {p : Program} {body : Body} {bb : BasicBlock}
    {defId : DefId} {b i : Nat} {l l1 : List LocalSlot}
    {cm : CallerMemory} {m : MemoryState} {discr : Operand}
    {targets : SwitchTargets} {bv : Bool} {target : BasicBlockId}
    (hBody : Trusted.MirSemantics.getElem? p.bodies defId = some body)
    (hBB : Trusted.MirSemantics.getElem? body.basicBlocks b = some bb)
    (hStmt : Trusted.MirSemantics.getElem? bb.statements i = none)
    (hEnd : Nat.beq i bb.statements.length = true)
    (hTerm : bb.terminator = .switchInt discr targets)
    (hOp : evalPrimitiveOperandV2 body.locals l m discr = .ok (.bool bv, l1, m))
    (hTgt : evalBoolSwitchBranches bv targets.otherwise targets.branches = .ok target) :
    evalStepV2 p (stateV2 (frameV2 defId b i l) cm m) =
      .step (stateV2 (frameV2 defId target 0 l1) cm m) := by
  rw [evalStepV2_term hBody hBB hStmt hEnd (by rw [hTerm]; rfl)]
  unfold evalTerminatorV2; rw [hTerm]; dsimp only; rw [hOp]; dsimp only; rw [hTgt]; rfl

private theorem step_switchInt_scalar {p : Program} {body : Body} {bb : BasicBlock}
    {defId : DefId} {b i : Nat} {l l1 : List LocalSlot}
    {cm : CallerMemory} {m : MemoryState} {discr : Operand}
    {targets : SwitchTargets} {sv : ScalarVal} {target : BasicBlockId}
    (hBody : Trusted.MirSemantics.getElem? p.bodies defId = some body)
    (hBB : Trusted.MirSemantics.getElem? body.basicBlocks b = some bb)
    (hStmt : Trusted.MirSemantics.getElem? bb.statements i = none)
    (hEnd : Nat.beq i bb.statements.length = true)
    (hTerm : bb.terminator = .switchInt discr targets)
    (hOp : evalPrimitiveOperandV2 body.locals l m discr = .ok (.scalar sv, l1, m))
    (hTgt : evalSwitchBranches sv.width sv.bits targets.otherwise targets.branches = .ok target) :
    evalStepV2 p (stateV2 (frameV2 defId b i l) cm m) =
      .step (stateV2 (frameV2 defId target 0 l1) cm m) := by
  rw [evalStepV2_term hBody hBB hStmt hEnd (by rw [hTerm]; rfl)]
  unfold evalTerminatorV2; rw [hTerm]; dsimp only; rw [hOp]; dsimp only; rw [hTgt]; rfl

private theorem finish_return_block
    (bb : BasicBlockId) (retNat expectedNat : Nat)
    (cm : CallerMemory) (hCallerValid : validCallerMemory cm = true)
    {l lRet : List LocalSlot}
    (hConst : evalStepV2 prog0 (stateV2 (frameV2 0 bb 0 l) cm (entryMemoryWithCaller cm)) =
      .step (stateV2 (frameV2 0 bb 1 lRet) cm (entryMemoryWithCaller cm)))
    (hGoto : evalStepV2 prog0 (stateV2 (frameV2 0 bb 1 lRet) cm (entryMemoryWithCaller cm)) =
      .step (stateV2 (frameV2 0 19 0 lRet) cm (entryMemoryWithCaller cm)))
    (hRetSlot : Trusted.MirSemantics.getElem? lRet 0 =
      some (.immediate (some (Spec.u32Val (BitVec.ofNat 32 retNat)))))
    (hRetEq : expectedNat = retNat) :
    RunsV2 prog0
      (fun o => o = .returned ⟨Spec.u32Val (BitVec.ofNat 32 expectedNat), cm⟩)
      (stateV2 (frameV2 0 bb 0 l) cm (entryMemoryWithCaller cm)) := by
  rw [hRetEq]
  have hDone : evalStepV2 prog0 (stateV2 (frameV2 0 19 0 lRet) cm (entryMemoryWithCaller cm)) =
      .done (.returned ⟨Spec.u32Val (BitVec.ofNat 32 retNat), cm⟩) :=
    evalStepV2_return_entry_ok hCallerValid hBody0 rfl rfl rfl rfl rfl rfl hRetSlot rfl rfl rfl
  exact runsV2_step hConst (runsV2_step hGoto (runsV2_done hDone rfl))

private abbrev initSlots (y : BitVec 64) (m : BitVec 32) : List LocalSlot :=
  [.immediate none, .immediate (some (Spec.i64Val y)), .immediate (some (Spec.u32Val m)),
   .immediate none, .dead, .dead, .dead,
   .immediate none, .immediate none, .immediate none, .immediate none,
   .dead, .dead, .dead,
   .immediate none, .immediate none, .immediate none, .immediate none,
   .dead, .dead, .dead,
   .immediate none, .immediate none, .immediate none, .immediate none]

private theorem run_feb_mod400 (y : BitVec 64) (m : BitVec 32) (cm : CallerMemory)
    (hCallerValid : validCallerMemory cm = true)
    (hm2 : m.toNat = 2)
    (hb4 : (y.toInt % 4 == 0) = true)
    (hb100 : (y.toInt % 100 != 0) = false) :
    let u : LocalSlot := .immediate none
    let sy : LocalSlot := .immediate (some (Spec.i64Val y))
    let sm : LocalSlot := .immediate (some (Spec.u32Val m))
    let d : LocalSlot := .dead
    RunsV2 prog0 (fun o => o = Spec.expectedReturn y m cm)
      (stateV2 (frameV2 0 12 0 [u, sy, sm, u, d, d, d, u, u, u, u, u, u, d, u, u, u, u, d, d, d, u, u, u, u])
        cm (entryMemoryWithCaller cm)) := by
  dsimp only
  obtain ⟨bMin, hMinEq⟩ := evalBinOp_eq_i64_min y
  obtain ⟨sv400, hRem400, hW400, hS400, hChk400, hDec400⟩ := evalBinOp_rem_i64_pos y 400 (by decide) (by decide)
  have hEq400 : evalBinOp .eq (.scalar sv400) (.scalar ⟨.i64, true, BitVec.ofNat 128 0⟩) =
      .ok (.bool (y.toInt % 400 == 0)) := by
    rw [evalBinOp_eq_zero_i64 sv400 hW400 hS400, hDec400, intTmod_eq_zero_iff_emod y.toInt 400]
    rfl
  apply runsV2_step (evalStepV2_storageDead hBody0 rfl rfl rfl rfl rfl rfl)
  apply runsV2_step (evalStepV2_storageDead hBody0 rfl rfl rfl rfl rfl rfl)
  apply runsV2_step (evalStepV2_storageLive hBody0 rfl rfl rfl rfl rfl rfl)
  apply runsV2_step (evalStepV2_storageLive hBody0 rfl rfl rfl rfl rfl rfl)
  apply runsV2_step (evalStepV2_storageLive hBody0 rfl rfl rfl rfl rfl rfl)
  apply runsV2_step (evalStepV2_assign_local hBody0 rfl rfl rfl rfl (writePlaceDestV2_immediate_ok (i64_checkValV2 y) rfl rfl))
  apply runsV2_step (evalStepV2_assign_local hBody0 rfl rfl rfl (evalRvalueV2_binaryOp_ok rfl rfl (evalBinOp_eq_pos_zero 400 (by decide) (by decide))) (writePlaceDestV2_immediate_ok rfl rfl rfl))
  apply runsV2_step (step_assert_bool hBody0 rfl rfl rfl rfl rfl)
  apply runsV2_step (evalStepV2_assign_local hBody0 rfl rfl rfl (evalRvalueV2_binaryOp_ok rfl rfl (evalBinOp_eq_pos_neg1 400 (by decide))) (writePlaceDestV2_immediate_ok rfl rfl rfl))
  apply runsV2_step (evalStepV2_assign_local hBody0 rfl rfl rfl (evalRvalueV2_binaryOp_ok rfl rfl hMinEq) (writePlaceDestV2_immediate_ok rfl rfl rfl))
  apply runsV2_step (evalStepV2_assign_local hBody0 rfl rfl rfl (evalRvalueV2_binaryOp_ok rfl rfl (evalBinOp_bitAnd_false bMin)) (writePlaceDestV2_immediate_ok rfl rfl rfl))
  apply runsV2_step (step_assert_bool hBody0 rfl rfl rfl rfl rfl)
  apply runsV2_step (evalStepV2_assign_local hBody0 rfl rfl rfl (evalRvalueV2_binaryOp_ok rfl rfl hRem400) (writePlaceDestV2_immediate_ok hChk400 rfl rfl))
  apply runsV2_step (evalStepV2_storageDead hBody0 rfl rfl rfl rfl rfl rfl)
  apply runsV2_step (evalStepV2_assign_local hBody0 rfl rfl rfl (evalRvalueV2_binaryOp_ok rfl rfl hEq400) (writePlaceDestV2_immediate_ok rfl rfl rfl))
  cases hb400 : (y.toInt % 400 == 0) with
  | true =>
    apply runsV2_step (step_switchInt_bool (bv := true) hBody0 rfl rfl rfl rfl rfl rfl)
    apply runsV2_step (evalStepV2_storageDead hBody0 rfl rfl rfl rfl rfl rfl)
    apply runsV2_step (evalStepV2_storageDead hBody0 rfl rfl rfl rfl rfl rfl)
    apply runsV2_step (evalStepV2_goto hBody0 rfl rfl rfl rfl)
    have hExp : Spec.expectedDaysNat y.toInt m.toNat = 29 := by
      simp [Spec.expectedDaysNat, Spec.isGregorianLeapYear, hm2, hb4, hb100, hb400]
    exact finish_return_block 16 29 (Spec.expectedDaysNat y.toInt m.toNat) cm hCallerValid
      (evalStepV2_assign_local hBody0 rfl rfl rfl rfl (writePlaceDestV2_immediate_ok rfl rfl rfl))
      (evalStepV2_goto hBody0 rfl rfl rfl rfl) rfl hExp
  | false =>
    apply runsV2_step (step_switchInt_bool (bv := false) hBody0 rfl rfl rfl rfl rfl rfl)
    apply runsV2_step (evalStepV2_storageDead hBody0 rfl rfl rfl rfl rfl rfl)
    apply runsV2_step (evalStepV2_storageDead hBody0 rfl rfl rfl rfl rfl rfl)
    apply runsV2_step (evalStepV2_goto hBody0 rfl rfl rfl rfl)
    have hExp : Spec.expectedDaysNat y.toInt m.toNat = 28 := by
      simp [Spec.expectedDaysNat, Spec.isGregorianLeapYear, hm2, hb4, hb100, hb400]
    exact finish_return_block 2 28 (Spec.expectedDaysNat y.toInt m.toNat) cm hCallerValid
      (evalStepV2_assign_local hBody0 rfl rfl rfl rfl (writePlaceDestV2_immediate_ok rfl rfl rfl))
      (evalStepV2_goto hBody0 rfl rfl rfl rfl) rfl hExp

private theorem run_feb_mod100 (y : BitVec 64) (m : BitVec 32) (cm : CallerMemory)
    (hCallerValid : validCallerMemory cm = true)
    (hm2 : m.toNat = 2)
    (hb4 : (y.toInt % 4 == 0) = true) :
    let u : LocalSlot := .immediate none
    let sy : LocalSlot := .immediate (some (Spec.i64Val y))
    let sm : LocalSlot := .immediate (some (Spec.u32Val m))
    let d : LocalSlot := .dead
    RunsV2 prog0 (fun o => o = Spec.expectedReturn y m cm)
      (stateV2 (frameV2 0 8 0 [u, sy, sm, u, u, u, d, u, u, u, u, d, d, d, u, u, u, u, d, d, d, u, u, u, u])
        cm (entryMemoryWithCaller cm)) := by
  dsimp only
  obtain ⟨bMin, hMinEq⟩ := evalBinOp_eq_i64_min y
  obtain ⟨sv100, hRem100, hW100, hS100, hChk100, hDec100⟩ := evalBinOp_rem_i64_pos y 100 (by decide) (by decide)
  have hNe100 : evalBinOp .ne (.scalar sv100) (.scalar ⟨.i64, true, BitVec.ofNat 128 0⟩) =
      .ok (.bool (y.toInt % 100 != 0)) := by
    rw [evalBinOp_ne_zero_i64 sv100 hW100 hS100, hDec100]
    change Except.ok (Val.bool (!(intTmod y.toInt (Int.ofNat 100) == 0))) = Except.ok (Val.bool (!(y.toInt % 100 == 0)))
    rw [intTmod_eq_zero_iff_emod y.toInt 100]
    rfl
  apply runsV2_step (evalStepV2_storageDead hBody0 rfl rfl rfl rfl rfl rfl)
  apply runsV2_step (evalStepV2_storageDead hBody0 rfl rfl rfl rfl rfl rfl)
  apply runsV2_step (evalStepV2_storageLive hBody0 rfl rfl rfl rfl rfl rfl)
  apply runsV2_step (evalStepV2_storageLive hBody0 rfl rfl rfl rfl rfl rfl)
  apply runsV2_step (evalStepV2_storageLive hBody0 rfl rfl rfl rfl rfl rfl)
  apply runsV2_step (evalStepV2_assign_local hBody0 rfl rfl rfl rfl (writePlaceDestV2_immediate_ok (i64_checkValV2 y) rfl rfl))
  apply runsV2_step (evalStepV2_assign_local hBody0 rfl rfl rfl (evalRvalueV2_binaryOp_ok rfl rfl (evalBinOp_eq_pos_zero 100 (by decide) (by decide))) (writePlaceDestV2_immediate_ok rfl rfl rfl))
  apply runsV2_step (step_assert_bool hBody0 rfl rfl rfl rfl rfl)
  apply runsV2_step (evalStepV2_assign_local hBody0 rfl rfl rfl (evalRvalueV2_binaryOp_ok rfl rfl (evalBinOp_eq_pos_neg1 100 (by decide))) (writePlaceDestV2_immediate_ok rfl rfl rfl))
  apply runsV2_step (evalStepV2_assign_local hBody0 rfl rfl rfl (evalRvalueV2_binaryOp_ok rfl rfl hMinEq) (writePlaceDestV2_immediate_ok rfl rfl rfl))
  apply runsV2_step (evalStepV2_assign_local hBody0 rfl rfl rfl (evalRvalueV2_binaryOp_ok rfl rfl (evalBinOp_bitAnd_false bMin)) (writePlaceDestV2_immediate_ok rfl rfl rfl))
  apply runsV2_step (step_assert_bool hBody0 rfl rfl rfl rfl rfl)
  apply runsV2_step (evalStepV2_assign_local hBody0 rfl rfl rfl (evalRvalueV2_binaryOp_ok rfl rfl hRem100) (writePlaceDestV2_immediate_ok hChk100 rfl rfl))
  apply runsV2_step (evalStepV2_storageDead hBody0 rfl rfl rfl rfl rfl rfl)
  apply runsV2_step (evalStepV2_assign_local hBody0 rfl rfl rfl (evalRvalueV2_binaryOp_ok rfl rfl hNe100) (writePlaceDestV2_immediate_ok rfl rfl rfl))
  cases hb100 : (y.toInt % 100 != 0) with
  | true =>
    apply runsV2_step (step_switchInt_bool (bv := true) hBody0 rfl rfl rfl rfl rfl rfl)
    apply runsV2_step (evalStepV2_storageDead hBody0 rfl rfl rfl rfl rfl rfl)
    apply runsV2_step (evalStepV2_storageDead hBody0 rfl rfl rfl rfl rfl rfl)
    apply runsV2_step (evalStepV2_goto hBody0 rfl rfl rfl rfl)
    have hExp : Spec.expectedDaysNat y.toInt m.toNat = 29 := by
      simp [Spec.expectedDaysNat, Spec.isGregorianLeapYear, hm2, hb4, hb100]
    exact finish_return_block 16 29 (Spec.expectedDaysNat y.toInt m.toNat) cm hCallerValid
      (evalStepV2_assign_local hBody0 rfl rfl rfl rfl (writePlaceDestV2_immediate_ok rfl rfl rfl))
      (evalStepV2_goto hBody0 rfl rfl rfl rfl) rfl hExp
  | false =>
    apply runsV2_step (step_switchInt_bool (bv := false) hBody0 rfl rfl rfl rfl rfl rfl)
    exact run_feb_mod400 y m cm hCallerValid hm2 hb4 hb100

private theorem run_feb_mod4 (y : BitVec 64) (m : BitVec 32) (cm : CallerMemory)
    (hCallerValid : validCallerMemory cm = true)
    (hm2 : m.toNat = 2) :
    RunsV2 prog0 (fun o => o = Spec.expectedReturn y m cm)
      (stateV2 (frameV2 0 3 0 (initSlots y m)) cm (entryMemoryWithCaller cm)) := by
  obtain ⟨bMin, hMinEq⟩ := evalBinOp_eq_i64_min y
  obtain ⟨sv4, hRem4, hW4, hS4, hChk4, hDec4⟩ := evalBinOp_rem_i64_pos y 4 (by decide) (by decide)
  have hEq4 : evalBinOp .eq (.scalar sv4) (.scalar ⟨.i64, true, BitVec.ofNat 128 0⟩) =
      .ok (.bool (y.toInt % 4 == 0)) := by
    rw [evalBinOp_eq_zero_i64 sv4 hW4 hS4, hDec4, intTmod_eq_zero_iff_emod y.toInt 4]
    rfl
  apply runsV2_step (evalStepV2_storageLive hBody0 rfl rfl rfl rfl rfl rfl)
  apply runsV2_step (evalStepV2_storageLive hBody0 rfl rfl rfl rfl rfl rfl)
  apply runsV2_step (evalStepV2_storageLive hBody0 rfl rfl rfl rfl rfl rfl)
  apply runsV2_step (evalStepV2_assign_local hBody0 rfl rfl rfl rfl (writePlaceDestV2_immediate_ok (i64_checkValV2 y) rfl rfl))
  apply runsV2_step (evalStepV2_assign_local hBody0 rfl rfl rfl (evalRvalueV2_binaryOp_ok rfl rfl (evalBinOp_eq_pos_zero 4 (by decide) (by decide))) (writePlaceDestV2_immediate_ok rfl rfl rfl))
  apply runsV2_step (step_assert_bool hBody0 rfl rfl rfl rfl rfl)
  apply runsV2_step (evalStepV2_assign_local hBody0 rfl rfl rfl (evalRvalueV2_binaryOp_ok rfl rfl (evalBinOp_eq_pos_neg1 4 (by decide))) (writePlaceDestV2_immediate_ok rfl rfl rfl))
  apply runsV2_step (evalStepV2_assign_local hBody0 rfl rfl rfl (evalRvalueV2_binaryOp_ok rfl rfl hMinEq) (writePlaceDestV2_immediate_ok rfl rfl rfl))
  apply runsV2_step (evalStepV2_assign_local hBody0 rfl rfl rfl (evalRvalueV2_binaryOp_ok rfl rfl (evalBinOp_bitAnd_false bMin)) (writePlaceDestV2_immediate_ok rfl rfl rfl))
  apply runsV2_step (step_assert_bool hBody0 rfl rfl rfl rfl rfl)
  apply runsV2_step (evalStepV2_assign_local hBody0 rfl rfl rfl (evalRvalueV2_binaryOp_ok rfl rfl hRem4) (writePlaceDestV2_immediate_ok hChk4 rfl rfl))
  apply runsV2_step (evalStepV2_storageDead hBody0 rfl rfl rfl rfl rfl rfl)
  apply runsV2_step (evalStepV2_assign_local hBody0 rfl rfl rfl (evalRvalueV2_binaryOp_ok rfl rfl hEq4) (writePlaceDestV2_immediate_ok rfl rfl rfl))
  cases hb4 : (y.toInt % 4 == 0) with
  | false =>
    apply runsV2_step (step_switchInt_bool (bv := false) hBody0 rfl rfl rfl rfl rfl rfl)
    apply runsV2_step (evalStepV2_storageDead hBody0 rfl rfl rfl rfl rfl rfl)
    apply runsV2_step (evalStepV2_storageDead hBody0 rfl rfl rfl rfl rfl rfl)
    apply runsV2_step (evalStepV2_goto hBody0 rfl rfl rfl rfl)
    have hExp : Spec.expectedDaysNat y.toInt m.toNat = 28 := by
      simp [Spec.expectedDaysNat, Spec.isGregorianLeapYear, hm2, hb4]
    exact finish_return_block 2 28 (Spec.expectedDaysNat y.toInt m.toNat) cm hCallerValid
      (evalStepV2_assign_local hBody0 rfl rfl rfl rfl (writePlaceDestV2_immediate_ok rfl rfl rfl))
      (evalStepV2_goto hBody0 rfl rfl rfl rfl) rfl hExp
  | true =>
    apply runsV2_step (step_switchInt_bool (bv := true) hBody0 rfl rfl rfl rfl rfl rfl)
    exact run_feb_mod100 y m cm hCallerValid hm2 hb4

private theorem evalSwitchBranches_cons_ne (m : BitVec 32) (k : Nat) (tgt other : BasicBlockId)
    (rest : List (BitVec 128 × BasicBlockId))
    (hk : k ≤ 12) (hne : m.toNat ≠ k) :
    evalSwitchBranches .i32 (BitVec.ofNat 128 m.toNat) other ((BitVec.ofNat 128 k, tgt) :: rest) =
      evalSwitchBranches .i32 (BitVec.ofNat 128 m.toNat) other rest := by
  have hk32 : k < intWidthModulus .i32 := Nat.lt_of_le_of_lt hk (by decide)
  have hk128 : k < 2 ^ 128 := Nat.lt_of_le_of_lt hk (by decide)
  have h128 : (BitVec.ofNat 128 k).toNat = k := Nat.mod_eq_of_lt hk128
  have htk : truncateBits .i32 (BitVec.ofNat 128 k) = BitVec.ofNat 128 k :=
    truncateBits_of_toNat_lt (by rw [h128]; exact hk32)
  have htm : truncateBits .i32 (BitVec.ofNat 128 m.toNat) = BitVec.ofNat 128 m.toNat := u32_trunc m
  have hNeq : (BitVec.ofNat 128 m.toNat == BitVec.ofNat 128 k) = false := by
    apply beq_false_of_ne
    intro hEq
    have hTo := congrArg BitVec.toNat hEq
    rw [ofNat128_toNat_u32, h128] at hTo
    exact hne hTo
  change (if (truncateBits .i32 (BitVec.ofNat 128 k) != BitVec.ofNat 128 k) = true then
            .error .unsupported
          else if (truncateBits .i32 (BitVec.ofNat 128 m.toNat) ==
                   truncateBits .i32 (BitVec.ofNat 128 k)) = true then
            .ok tgt
          else
            evalSwitchBranches .i32 (BitVec.ofNat 128 m.toNat) other rest) =
    evalSwitchBranches .i32 (BitVec.ofNat 128 m.toNat) other rest
  rw [htk, htm, hNeq, bne_self_eq_false]
  rfl

private theorem days_in_month_correct (y : BitVec 64) (m : BitVec 32) (cm : CallerMemory)
    (hValid : ValidEntryArgsV2 Captured.body_0 ⟨[Spec.i64Val y, Spec.u32Val m], cm⟩) :
    WellFormedV2 prog0 ⟨[Spec.i64Val y, Spec.u32Val m], cm⟩ ∧
    BehaviorV2 prog0 ⟨[Spec.i64Val y, Spec.u32Val m], cm⟩ (Spec.expectedReturn y m cm) := by
  have hCallerValid := hValid.1
  have hArgsMatch := hValid.2.1
  have hRefs := hValid.2.2.1
  have hDisj := hValid.2.2.2.1
  have hEntryEq : entryMemoryForArgsV2 cm
      ((Captured.body_0.locals.drop 1).take Captured.body_0.argumentCount)
      [Spec.i64Val y, Spec.u32Val m] = entryMemoryWithCaller cm := by
    apply entryMemoryForArgsV2_eq_entryMemoryWithCaller
    change 1 ≤ (if entryMemory.nextAllocId ≤ maxAllocAndProvId cm.allocations + 1 then
      maxAllocAndProvId cm.allocations + 1 else entryMemory.nextAllocId)
    split
    · exact Nat.succ_le_succ (Nat.zero_le _)
    · rename_i hNotLe
      exact Nat.le_trans (Nat.succ_le_succ (Nat.zero_le _))
        (Nat.le_of_lt (Nat.lt_of_not_ge hNotLe))
  have hInit : initStateV2 prog0 ⟨[Spec.i64Val y, Spec.u32Val m], cm⟩ =
      .ok (stateV2 (frameV2 0 0 0 (initSlots y m)) cm (entryMemoryWithCaller cm)) := by
    rw [← hEntryEq]
    exact initStateV2_ok_of (p := prog0)
      (q := ⟨[Spec.i64Val y, Spec.u32Val m], cm⟩) (body := Captured.body_0)
      rfl rfl hCallerValid hBody0 rfl rfl rfl rfl rfl rfl rfl
      hArgsMatch hRefs hDisj
  refine wellFormed_and_behaviorV2_of_runsV2 hInit ?_
  apply runsV2_step (evalStepV2_nop hBody0 rfl rfl)
  have hSwEq : ∀ target : BasicBlockId,
      evalSwitchBranches .i32 (BitVec.ofNat 128 m.toNat) 1
        [ ((BitVec.ofNat 128 1), 5), ((BitVec.ofNat 128 3), 5), ((BitVec.ofNat 128 5), 5),
          ((BitVec.ofNat 128 7), 5), ((BitVec.ofNat 128 8), 5), ((BitVec.ofNat 128 10), 5),
          ((BitVec.ofNat 128 12), 5), ((BitVec.ofNat 128 4), 4), ((BitVec.ofNat 128 6), 4),
          ((BitVec.ofNat 128 9), 4), ((BitVec.ofNat 128 11), 4), ((BitVec.ofNat 128 2), 3) ] =
        .ok target →
      evalStepV2 prog0 (stateV2 (frameV2 0 0 1 (initSlots y m)) cm (entryMemoryWithCaller cm)) =
        .step (stateV2 (frameV2 0 target 0 (initSlots y m)) cm (entryMemoryWithCaller cm)) :=
    fun target hBr => step_switchInt_scalar hBody0 rfl rfl rfl rfl rfl hBr
  cases Decidable.em (m.toNat = 1 ∨ m.toNat = 3 ∨ m.toNat = 5 ∨ m.toNat = 7 ∨
      m.toNat = 8 ∨ m.toNat = 10 ∨ m.toNat = 12) with
  | inl hm31 =>
    have hBr : evalSwitchBranches .i32 (BitVec.ofNat 128 m.toNat) 1
        [ ((BitVec.ofNat 128 1), 5), ((BitVec.ofNat 128 3), 5), ((BitVec.ofNat 128 5), 5),
          ((BitVec.ofNat 128 7), 5), ((BitVec.ofNat 128 8), 5), ((BitVec.ofNat 128 10), 5),
          ((BitVec.ofNat 128 12), 5), ((BitVec.ofNat 128 4), 4), ((BitVec.ofNat 128 6), 4),
          ((BitVec.ofNat 128 9), 4), ((BitVec.ofNat 128 11), 4), ((BitVec.ofNat 128 2), 3) ] = .ok 5 := by
      rcases hm31 with h | h | h | h | h | h | h <;> (rw [h]; rfl)
    have hExp : Spec.expectedDaysNat y.toInt m.toNat = 31 := by
      rcases hm31 with h | h | h | h | h | h | h <;> simp [Spec.expectedDaysNat, h]
    exact runsV2_step (hSwEq 5 hBr)
      (finish_return_block 5 31 (Spec.expectedDaysNat y.toInt m.toNat) cm hCallerValid
        (evalStepV2_assign_local hBody0 rfl rfl rfl rfl (writePlaceDestV2_immediate_ok rfl rfl rfl))
        (evalStepV2_goto hBody0 rfl rfl rfl rfl) rfl hExp)
  | inr hm31 =>
    cases Decidable.em (m.toNat = 4 ∨ m.toNat = 6 ∨ m.toNat = 9 ∨ m.toNat = 11) with
    | inl hm30 =>
      have hBr : evalSwitchBranches .i32 (BitVec.ofNat 128 m.toNat) 1
          [ ((BitVec.ofNat 128 1), 5), ((BitVec.ofNat 128 3), 5), ((BitVec.ofNat 128 5), 5),
            ((BitVec.ofNat 128 7), 5), ((BitVec.ofNat 128 8), 5), ((BitVec.ofNat 128 10), 5),
            ((BitVec.ofNat 128 12), 5), ((BitVec.ofNat 128 4), 4), ((BitVec.ofNat 128 6), 4),
            ((BitVec.ofNat 128 9), 4), ((BitVec.ofNat 128 11), 4), ((BitVec.ofNat 128 2), 3) ] = .ok 4 := by
        rcases hm30 with h | h | h | h <;> (rw [h]; rfl)
      have hExp : Spec.expectedDaysNat y.toInt m.toNat = 30 := by
        rcases hm30 with h | h | h | h <;> simp [Spec.expectedDaysNat, h]
      exact runsV2_step (hSwEq 4 hBr)
        (finish_return_block 4 30 (Spec.expectedDaysNat y.toInt m.toNat) cm hCallerValid
          (evalStepV2_assign_local hBody0 rfl rfl rfl rfl (writePlaceDestV2_immediate_ok rfl rfl rfl))
          (evalStepV2_goto hBody0 rfl rfl rfl rfl) rfl hExp)
    | inr hm30 =>
      cases Decidable.em (m.toNat = 2) with
      | inl hm2 =>
        have hBr : evalSwitchBranches .i32 (BitVec.ofNat 128 m.toNat) 1
            [ ((BitVec.ofNat 128 1), 5), ((BitVec.ofNat 128 3), 5), ((BitVec.ofNat 128 5), 5),
              ((BitVec.ofNat 128 7), 5), ((BitVec.ofNat 128 8), 5), ((BitVec.ofNat 128 10), 5),
              ((BitVec.ofNat 128 12), 5), ((BitVec.ofNat 128 4), 4), ((BitVec.ofNat 128 6), 4),
              ((BitVec.ofNat 128 9), 4), ((BitVec.ofNat 128 11), 4), ((BitVec.ofNat 128 2), 3) ] = .ok 3 := by
          rw [hm2]; rfl
        exact runsV2_step (hSwEq 3 hBr) (run_feb_mod4 y m cm hCallerValid hm2)
      | inr hm2 =>
        have h1  : m.toNat ≠ 1  := fun h => hm31 (Or.inl h)
        have h3  : m.toNat ≠ 3  := fun h => hm31 (Or.inr (Or.inl h))
        have h5  : m.toNat ≠ 5  := fun h => hm31 (Or.inr (Or.inr (Or.inl h)))
        have h7  : m.toNat ≠ 7  := fun h => hm31 (Or.inr (Or.inr (Or.inr (Or.inl h))))
        have h8  : m.toNat ≠ 8  := fun h => hm31 (Or.inr (Or.inr (Or.inr (Or.inr (Or.inl h)))))
        have h10 : m.toNat ≠ 10 := fun h => hm31 (Or.inr (Or.inr (Or.inr (Or.inr (Or.inr (Or.inl h))))))
        have h12 : m.toNat ≠ 12 := fun h => hm31 (Or.inr (Or.inr (Or.inr (Or.inr (Or.inr (Or.inr h))))))
        have h4  : m.toNat ≠ 4  := fun h => hm30 (Or.inl h)
        have h6  : m.toNat ≠ 6  := fun h => hm30 (Or.inr (Or.inl h))
        have h9  : m.toNat ≠ 9  := fun h => hm30 (Or.inr (Or.inr (Or.inl h)))
        have h11 : m.toNat ≠ 11 := fun h => hm30 (Or.inr (Or.inr (Or.inr h)))
        have hBr : evalSwitchBranches .i32 (BitVec.ofNat 128 m.toNat) 1
            [ ((BitVec.ofNat 128 1), 5), ((BitVec.ofNat 128 3), 5), ((BitVec.ofNat 128 5), 5),
              ((BitVec.ofNat 128 7), 5), ((BitVec.ofNat 128 8), 5), ((BitVec.ofNat 128 10), 5),
              ((BitVec.ofNat 128 12), 5), ((BitVec.ofNat 128 4), 4), ((BitVec.ofNat 128 6), 4),
              ((BitVec.ofNat 128 9), 4), ((BitVec.ofNat 128 11), 4), ((BitVec.ofNat 128 2), 3) ] = .ok 1 := by
          rw [evalSwitchBranches_cons_ne m 1 _ _ _ (by decide) h1,
              evalSwitchBranches_cons_ne m 3 _ _ _ (by decide) h3,
              evalSwitchBranches_cons_ne m 5 _ _ _ (by decide) h5,
              evalSwitchBranches_cons_ne m 7 _ _ _ (by decide) h7,
              evalSwitchBranches_cons_ne m 8 _ _ _ (by decide) h8,
              evalSwitchBranches_cons_ne m 10 _ _ _ (by decide) h10,
              evalSwitchBranches_cons_ne m 12 _ _ _ (by decide) h12,
              evalSwitchBranches_cons_ne m 4 _ _ _ (by decide) h4,
              evalSwitchBranches_cons_ne m 6 _ _ _ (by decide) h6,
              evalSwitchBranches_cons_ne m 9 _ _ _ (by decide) h9,
              evalSwitchBranches_cons_ne m 11 _ _ _ (by decide) h11,
              evalSwitchBranches_cons_ne m 2 _ _ _ (by decide) hm2]
          rfl
        have hExp : Spec.expectedDaysNat y.toInt m.toNat = 0 := by
          simp [Spec.expectedDaysNat, h1, hm2, h3, h4, h5, h6, h7, h8, h9, h10, h11, h12]
        exact runsV2_step (hSwEq 1 hBr)
          (finish_return_block 1 0 (Spec.expectedDaysNat y.toInt m.toNat) cm hCallerValid
            (evalStepV2_assign_local hBody0 rfl rfl rfl rfl (writePlaceDestV2_immediate_ok rfl rfl rfl))
            (evalStepV2_goto hBody0 rfl rfl rfl rfl) rfl hExp)

public theorem verify : Expected.claim := by
  refine ⟨rfl, rfl, rfl, rfl, rfl, rfl, ?_, ?_⟩
  · intro defId body hFound
    cases defId with
    | zero =>
      have hEq : Captured.body_0 = body := Option.some.inj hFound
      subst hEq
      refine ⟨hFound, rfl, fun q hValid _ => ?_⟩
      cases q with
      | mk args cm =>
        have hArgsMatch := hValid.2.1
        cases args with
        | nil => cases hArgsMatch
        | cons v0 rest =>
          cases rest with
          | nil =>
            change (checkValV2 v0 (.int .i64 true) && false) = true at hArgsMatch
            cases hv0 : checkValV2 v0 (.int .i64 true) <;> (rw [hv0] at hArgsMatch; cases hArgsMatch)
          | cons v1 rest2 =>
            cases rest2 with
            | nil =>
              change (checkValV2 v0 (.int .i64 true) && (checkValV2 v1 (.int .i32 false) && true)) = true at hArgsMatch
              cases hv0 : checkValV2 v0 (.int .i64 true) with
              | false => rw [hv0] at hArgsMatch; cases hArgsMatch
              | true =>
                cases hv1 : checkValV2 v1 (.int .i32 false) with
                | false => rw [hv0, hv1] at hArgsMatch; cases hArgsMatch
                | true =>
                  obtain ⟨y, rfl⟩ := scalar_i64_of_checkValV2 v0 hv0
                  obtain ⟨m, rfl⟩ := scalar_u32_of_checkValV2 v1 hv1
                  exact (days_in_month_correct y m cm hValid).1
            | cons _ _ =>
              change (checkValV2 v0 (.int .i64 true) && (checkValV2 v1 (.int .i32 false) && false)) = true at hArgsMatch
              cases hv0 : checkValV2 v0 (.int .i64 true) <;> cases hv1 : checkValV2 v1 (.int .i32 false) <;>
                (rw [hv0, hv1] at hArgsMatch; cases hArgsMatch)
    | succ _ => cases hFound
  · intro y m cm
    dsimp only
    intro hValid
    exact (days_in_month_correct y m cm hValid).2

end Proof
