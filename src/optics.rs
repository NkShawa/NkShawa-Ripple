//! Small rim maps calculated once per cover off the UI thread.
//! The lens bends the two ambient lights along the rounded surface normal.
use image::{RgbaImage,Rgba};
pub(crate) struct Rims {
    pub wash:RgbaImage,
    pub bar:RgbaImage,
    pub rail:RgbaImage,
    pub sheet:RgbaImage,
}
impl Rims {
    pub fn new(bg:&RgbaImage)->Self {
        // Precompose light falloff and the dark reading scrim, once per cover.
        let wash=RgbaImage::from_fn(bg.width(),bg.height(),|x,y|{
            let u=x as f32/bg.width() as f32;
            let v=y as f32/bg.height() as f32;
            let sky=(1.-v).powi(2);
            let flare=(1.-(u-0.18).abs()).max(0.).powi(3)*sky;
            let src=bg.get_pixel(x,y);
            let mut dst=[6,10,25,255];
            for k in 0..3 {
                let cool=[19.,46.,90.][k]*flare;
                dst[k]=(dst[k] as f32+src[k] as f32*(0.045+sky*0.9)+cool).min(212.) as u8;
            }
            Rgba(dst)
        });
        Self { wash,bar:lens(bg,384,32,15.), rail:lens(bg,72,220,11.), sheet:lens(bg,184,132,12.) }
    }
}
fn lens(bg:&RgbaImage,w:u32,h:u32,r:f32)->RgbaImage{
    let (cx,cy)=(w as f32*0.5,h as f32*0.5);
    let (bx,by)=((bg.width()-1) as f32,(bg.height()-1) as f32);
    let mut out=RgbaImage::new(w,h);
    let edge=r*0.8;
    for (x,y,p) in out.enumerate_pixels_mut(){
        let u=x as f32+0.5-cx;
        let v=y as f32+0.5-cy;
        let dx=(u.abs()-cx+r).max(0.);
        let dy=(v.abs()-cy+r).max(0.);
        if dx+dy<r-edge {continue;}
        let len=(dx*dx+dy*dy).sqrt();
        let depth=r-len;
        if depth<0. || depth>=edge{continue;}
        let (nx,ny)=(dx.copysign(u)/len,dy.copysign(v)/len);
        let eta=1.-depth/edge;
        let bend=eta*eta;
        let a=(0.5+u/(2.*cx)-nx*bend*0.38).clamp(0.,1.);
        let b=(0.5+v/(2.*cy)-ny*bend*0.48).clamp(0.,1.);
        let light=bg.get_pixel((a*bx).round() as u32,(b*by).round() as u32);
        let spec=(-0.54*nx-0.84*ny).max(0.).powi(4)+0.58*(0.77*nx+0.64*ny).max(0.).powi(5);
        let rim=spec*bend*224.;
        let channel=|c:usize| (light[c] as f32*1.44+rim).min(255.) as u8;
        let mask=(depth*0.65).clamp(0.,1.);
        *p=Rgba([channel(0),channel(1),channel(2),(mask*eta*(96.+spec*112.)).min(255.) as u8]);
    }
    out
}
// Low resolution studio lights, computed once alongside the blurred cover.
pub fn aurora(art:&RgbaImage)->RgbaImage{
    RgbaImage::from_fn(art.width(),art.height(),|x,y|{
        let u=x as f32/art.width() as f32;
        let v=y as f32/art.height() as f32;
        let spot=|a:f32,b:f32,k:f32,l:f32| (-(u-a).powi(2)*k-(v-b).powi(2)*l).exp();
        let blue=spot(0.04,0.,8.,14.);
        let violet=spot(0.51,0.11,12.,18.);
        let peach=spot(1.02,0.275,23.,21.);
        let dusk=spot(0.4,0.36,17.,94.);
        let src=art.get_pixel(x,y);
        let mut dst=[5,12,30,255];
        for k in 0..3{
            dst[k]=(dst[k] as f32+src[k] as f32*(0.06+0.20*(1.-v))
                +[28.,108.,192.][k]*blue+[40.,60.,118.][k]*violet
                +[204.,102.,66.][k]*peach+[124.,60.,70.][k]*dusk).min(248.) as u8;
        }
        Rgba(dst)
    })
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test] fn aurora_keeps_a_dark_floor_and_opposed_lights(){
        let sky=aurora(&RgbaImage::from_pixel(96,60,Rgba([255;4])));
        let blue=sky.get_pixel(2,2);let warm=sky.get_pixel(94,16);
        assert!(blue[2]>blue[0] && warm[0]>warm[2]);
        assert!(sky.get_pixel(50,59)[2]<60);
    }
    #[test] fn rims_are_sparse_and_refract_both_axes(){
        let bg=RgbaImage::from_fn(96,60,|x,y|Rgba([x as u8*2,y as u8*3,40,255]));
        let maps=Rims::new(&bg);
        assert!(maps.wash.get_pixel(18,1)[2] > maps.wash.get_pixel(18,58)[2]);
        for m in [&maps.bar,&maps.rail,&maps.sheet]{
            let (x,y)=(m.width()/2,m.height()/2);
            assert_eq!(m.get_pixel(x,y)[3],0);
            assert_eq!(m.get_pixel(0,0)[3],0);
            assert!(m.get_pixel(x,1)[3]>m.get_pixel(x,4)[3]);
            assert_ne!(m.get_pixel(0,y)[0],m.get_pixel(3,y)[0]);
            assert_ne!(m.get_pixel(x,m.height()-1)[1],m.get_pixel(x,m.height()-4)[1]);
        }
    }
}