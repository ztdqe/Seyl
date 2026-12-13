//! Small pure helpers for the link-placement and preview geometry patch.
pub fn linked_position(tabs: impl IntoIterator<Item=(u64,Option<u64>)>, opener: Option<u64>) -> usize {
    let mut at=0; let mut found=false;
    for (id,parent) in tabs {
        if found && parent!=opener { return at; }
        at+=1;
        if Some(id)==opener { found=true; }
    }
    at
}
pub fn close_target(tabs: impl IntoIterator<Item=u64>, opener: Option<u64>, old_index: usize) -> Option<u64> {
    let mut last=None; let mut adjacent=None;
    for (i,id) in tabs.into_iter().enumerate() {
        if Some(id)==opener { return Some(id); }
        if i==old_index { adjacent=Some(id); }
        last=Some(id);
    }
    adjacent.or(last)
}
/// Logical pixels: x, y, width, height. Leave the existing top/side chrome untouched.
pub fn clamp_preview(rect:[i32;4], width:i32, height:i32, left:i32, top:i32)->[i32;4] {
    let left=left.clamp(0,width.max(0)); let top=top.clamp(0,height.max(0));
    let aw=(width-left).max(1); let ah=(height-top).max(1);
    let w=rect[2].clamp(280.min(aw),aw); let h=rect[3].clamp(200.min(ah),ah);
    [rect[0].clamp(left,(width-w).max(left)),rect[1].clamp(top,(height-h).max(top)),w,h]
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn normal_tabs_append_and_children_stay_together(){let tabs=[(1,None),(3,Some(1)),(4,Some(1)),(2,None)];assert_eq!(linked_position(tabs,Some(1)),3);assert_eq!(linked_position(tabs,None),4);assert_eq!(linked_position(tabs,Some(99)),4);}
    #[test] fn closing_returns_to_live_opener_or_old_neighbor(){assert_eq!(close_target([1,2,4],Some(1),2),Some(1));assert_eq!(close_target([1,2,4],Some(9),1),Some(2));assert_eq!(close_target([1,2],None,2),Some(2));assert_eq!(close_target([],None,0),None);}
    #[test] fn preview_is_bounded_even_on_small_windows(){assert_eq!(clamp_preview([-200,-10,900,900],1000,700,54,108),[54,108,900,592]);assert_eq!(clamp_preview([800,600,400,300],1000,700,54,108),[600,400,400,300]);assert_eq!(clamp_preview([9,9,500,500],200,150,54,108),[54,108,146,42]);}
}
