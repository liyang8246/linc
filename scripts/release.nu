#!/usr/bin/env nu

def main [v: string] {
    let v = ($v | str replace --regex '^v' '')
    if ($v !~ '^\d+\.\d+\.\d+$') { error make { msg: 'Usage: nu scripts/release.nu 0.1.0' } }
    if (^git status --porcelain | str trim) != '' { error make { msg: 'Working tree is not clean' } }
    let old = (open Cargo.toml | get workspace.package.version)
    if $old != $v {
        open --raw Cargo.toml | str replace ('version = "' + $old + '"') ('version = "' + $v + '"') | save -f Cargo.toml
        open --raw crates/linc-build/windows/packager.json | str replace --all ('"version": "' + $old + '"') ('"version": "' + $v + '"') | save -f crates/linc-build/windows/packager.json
        ^cargo update --workspace --offline | ignore
        ^git add -u
        ^git commit -m $"release: v($v)"
    }
    ^git tag -a $"v($v)" -m $"Linc v($v)"
    print $"Created v($v). Push: git push origin main --follow-tags"
}
