use std::fmt;

#[derive(PartialEq, Clone, Copy)]
pub enum RVReg {
  Zero,
  ReturnAddr,
  StackPtr,
  GlobalPtr,
  ThreadPtr,
  Tmp0,
  Tmp1,
  Tmp2,
  Save0FramePtr,
  Save1,
  Arg0Ret,
  Arg1Ret,
  Arg2,
  Arg3,
  Arg4,
  Arg5,
  Arg6,
  Arg7,
  Save2,
  Save3,
  Save4,
  Save5,
  Save6,
  Save7,
  Save8,
  Save9,
  Save10,
  Save11,
  Tmp3,
  Tmp4,
  Tmp5,
  Tmp6,
}

impl fmt::Display for RVReg {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    let s = match self {
      RVReg::Zero => "zero",
      RVReg::ReturnAddr => "ra",
      RVReg::StackPtr => "sp",
      RVReg::GlobalPtr => "gp",
      RVReg::ThreadPtr => "tp",
      RVReg::Tmp0 => "t0",
      RVReg::Tmp1 => "t1",
      RVReg::Tmp2 => "t2",
      RVReg::Save0FramePtr => "fp", // or "s0"
      RVReg::Save1 => "s1",
      RVReg::Arg0Ret => "a0",
      RVReg::Arg1Ret => "a1",
      RVReg::Arg2 => "a2",
      RVReg::Arg3 => "a3",
      RVReg::Arg4 => "a4",
      RVReg::Arg5 => "a5",
      RVReg::Arg6 => "a6",
      RVReg::Arg7 => "a7",
      RVReg::Save2 => "s2",
      RVReg::Save3 => "s3",
      RVReg::Save4 => "s4",
      RVReg::Save5 => "s5",
      RVReg::Save6 => "s6",
      RVReg::Save7 => "s7",
      RVReg::Save8 => "s8",
      RVReg::Save9 => "s9",
      RVReg::Save10 => "s10",
      RVReg::Save11 => "s11",
      RVReg::Tmp3 => "t3",
      RVReg::Tmp4 => "t4",
      RVReg::Tmp5 => "t5",
      RVReg::Tmp6 => "t6",
    };
    write!(f, "{}", s)
  }
}

impl fmt::Debug for RVReg {
  fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    fmt::Display::fmt(self, f)
  }
}

impl RVReg {
  pub const ARG_REGS: [RVReg; 8] = [
    RVReg::Arg0Ret,
    RVReg::Arg1Ret,
    RVReg::Arg2,
    RVReg::Arg3,
    RVReg::Arg4,
    RVReg::Arg5,
    RVReg::Arg6,
    RVReg::Arg7,
  ];

  const ORDER: [RVReg; 15] = [
    RVReg::Tmp0,
    RVReg::Tmp1,
    RVReg::Tmp2,
    RVReg::Tmp3,
    RVReg::Tmp4,
    RVReg::Tmp5,
    RVReg::Tmp6,
    RVReg::Arg0Ret,
    RVReg::Arg1Ret,
    RVReg::Arg2,
    RVReg::Arg3,
    RVReg::Arg4,
    RVReg::Arg5,
    RVReg::Arg6,
    RVReg::Arg7,
  ];

  pub fn next(&self) -> Option<Self> {
    if let Some(idx) = Self::ORDER.iter().position(|x| x == self)
      && idx + 1 < Self::ORDER.len()
    {
      Some(Self::ORDER[idx + 1])
    } else {
      None
    }
  }

  pub fn to_reg_number(&self) -> &'static str {
    match self {
      RVReg::Zero => "x0",
      RVReg::ReturnAddr => "x1",
      RVReg::StackPtr => "x2",
      RVReg::GlobalPtr => "x3",
      RVReg::ThreadPtr => "x4",
      RVReg::Tmp0 => "x5",
      RVReg::Tmp1 => "x6",
      RVReg::Tmp2 => "x7",
      RVReg::Save0FramePtr => "x8",
      RVReg::Save1 => "x9",
      RVReg::Arg0Ret => "x10",
      RVReg::Arg1Ret => "x11",
      RVReg::Arg2 => "x12",
      RVReg::Arg3 => "x13",
      RVReg::Arg4 => "x14",
      RVReg::Arg5 => "x15",
      RVReg::Arg6 => "x16",
      RVReg::Arg7 => "x17",
      RVReg::Save2 => "x18",
      RVReg::Save3 => "x19",
      RVReg::Save4 => "x20",
      RVReg::Save5 => "x21",
      RVReg::Save6 => "x22",
      RVReg::Save7 => "x23",
      RVReg::Save8 => "x24",
      RVReg::Save9 => "x25",
      RVReg::Save10 => "x26",
      RVReg::Save11 => "x27",
      RVReg::Tmp3 => "x28",
      RVReg::Tmp4 => "x29",
      RVReg::Tmp5 => "x30",
      RVReg::Tmp6 => "x31",
    }
  }
}
