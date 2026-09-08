import mark from "@shared/hush-mark.png";

export function Brand({ small }: { small?: boolean }) {
  if (small) {
    return (
      <div className="flex items-center gap-2.5">
        <img src={mark} alt="" className="h-7 w-7 rounded-lg" />
        <span className="text-[13px] font-semibold tracking-tight text-white">Hush</span>
      </div>
    );
  }

  return (
    <div className="flex flex-col items-center gap-3">
      <img src={mark} alt="" className="h-16 w-16 rounded-2xl shadow-panel" />
      <div className="text-center">
        <h1 className="text-[17px] font-semibold tracking-tight text-white">Hush</h1>
        <p className="text-[12px] text-zinc-500">Your secrets, sealed locally</p>
      </div>
    </div>
  );
}
