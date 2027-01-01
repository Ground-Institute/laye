// "but these are' layes' what  if laye adds another one"

//! 「[Opus 5.5] The routes to C at a name, one a line, as C's deploy sets them (ci/c.nix in」
//! 「[Opus 5.5] Ground-Institute/laye.ground.institute): `c-routes laye.ground.institute`.」

fn main() -> std::process::ExitCode {
    let Some(name) = std::env::args().nth(1) else {
        laye_said::broke("c-routes <name>: the name whose routes to C are printed").tell();
        return std::process::ExitCode::FAILURE;
    };
    for route in laye_said::at_c::routes(&name) {
        println!("{route}");
    }
    std::process::ExitCode::SUCCESS
}
