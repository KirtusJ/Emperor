/- Lean 4.19.0 development check. Each invocation imports one isolated
   application group into a fresh environment, separate from this tool. -/
import Lean
open Lean

namespace ApplicationAudit

def allowed : List Name := [``propext, ``Classical.choice, ``Quot.sound]

-- Reserved for a completed audit with an unexpected dependency. An import
-- failure or an exception must never satisfy a negative control.
def rejected : UInt32 := 23

def check (env : Environment) (modules : List Name) : IO UInt32 := do
  let mut roots : Array Name := #[]
  let mut excluded := 0
  for m in modules do
    let some idx := env.getModuleIdx? m | throw <| IO.userError s!"missing module {m}"
    let before := roots.size
    -- Module membership includes private and generated declarations.
    for name in env.header.moduleData[idx.toNat]!.constNames do
      let some info := env.checked.get.find? name | throw <| IO.userError s!"missing constant {name}"
      if info.isUnsafe then
        excluded := excluded + 1
      else
        roots := roots.push name
    if roots.size == before then throw <| IO.userError s!"no logical roots in {m}"
  -- Only the roots are selected by module. Follow their full dependencies.
  let visit : CollectAxioms.M Unit := roots.forM CollectAxioms.collect
  let (_, state) := (visit.run env).run {}
  IO.println s!"{modules}  {roots.size} logical roots, {excluded} unsafe declarations excluded"
  IO.println s!"axioms {state.axioms.toList}"
  let extra := state.axioms.filter (!allowed.contains ·)
  unless extra.isEmpty do
    IO.eprintln s!"unexpected axioms {extra.toList}"
    return rejected
  return 0

end ApplicationAudit

def main (args : List String) : IO UInt32 := do
  if args.isEmpty || args.eraseDups.length != args.length then
    throw <| IO.userError "expected distinct application modules"
  initSearchPath (← findSysroot)
  let modules := args.map Name.mkSimple
  let env ← importModules (modules.toArray.map fun m => { module := m }) {}
  ApplicationAudit.check env modules
