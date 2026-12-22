//! A receiver can accept an identical copy as data. It cannot select a
//! native call. The original binding remains usable after the refusal.
use splendida::fold::{
    self,
    stream::{Failure, Request, Stream},
    Checked,
};

pub fn reject_copy(code: Checked<'_>, dispatch: fn(Request<'_>) -> Option<u64>) {
    let data = code.image().to_vec();
    let proof = fold::prove_profile(code.profile(), code.abi(), &data, code.table()).unwrap();
    let copy = fold::check_profile(
        code.profile(),
        code.abi(),
        &data,
        code.table(),
        proof.as_bytes(),
    )
    .unwrap();
    assert_eq!(copy.image(), code.image());
    assert!(!core::ptr::eq(copy.image(), code.image()));
    let mut stream = Stream::new(&code).unwrap();
    assert_eq!(
        stream.check(&copy, 0, b"x", dispatch),
        Err(Failure::Unavailable)
    );
    assert_eq!(
        (stream.offset(), stream.events(), stream.state()),
        (0, 0, 0)
    );
    stream.check(&code, 0, b"x", dispatch).unwrap();
    assert_eq!(stream.offset(), 1);
}
