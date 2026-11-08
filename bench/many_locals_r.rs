fn main() {
    let mut a: i64 = 0; let mut b: i64 = 0; let mut c: i64 = 0; let mut d: i64 = 0; let mut e: i64 = 0;
    let mut f: i64 = 0; let mut g: i64 = 0; let mut h: i64 = 0; let mut i1: i64 = 0; let mut j: i64 = 0;
    let mut k: i64 = 0; let mut l: i64 = 0; let mut m: i64 = 0; let mut n: i64 = 0; let mut o: i64 = 0;
    let mut p: i64 = 0; let mut q: i64 = 0; let mut r: i64 = 0; let mut s: i64 = 0; let mut t: i64 = 0;
    let mut idx: i64 = 0;
    while idx < 5_000_000 {
        a+=1; b+=2; c+=3; d+=4; e+=5;
        f+=6; g+=7; h+=8; i1+=9; j+=10;
        k+=11; l+=12; m+=13; n+=14; o+=15;
        p+=16; q+=17; r+=18; s+=19; t+=20;
        idx+=1;
    }
    std::process::exit((a+b+c+d+e+f+g+h+i1+j+k+l+m+n+o+p+q+r+s+t) as i32);
}
