
/** The app's icon for a kind of file, as in its list: public/files.svg is a copy of crates/flowzip-app/ui/files.svg. */
const Kind = ({ of }: { of: string }) => <svg className="kind" aria-hidden="true"><use href={`/files.svg#${of}`} /></svg>;

/** A picture of the small window each download has (crates/flowzip-app/ui/download.html), with a made-up one. */
export const SmallWindow = () => (
  <div className="window small-window" role="img" aria-label="FlowZip’s small window: a ZIP at 39 percent, with 4,182 of its files ready to use.">
    <div className="in">
      <span className="what"><Kind of="zip" /><span><b>street-scenes-2026.zip</b>Extracting while it downloads</span></span>
      <span className="ends"><strong>39%</strong><span className="ink">2 minutes left</span></span>
      <span className="progress"><i style={{ width: "39%" }} /></span>
      <span className="ends"><span>7.1 of 18.4 GB</span><span>84 MB/s</span></span>
      <span className="ends ink"><span>4,182 files ready to use</span><span className="link">Open folder</span></span>
    </div>
    <div className="low"><span>Cancel</span><span className="btn">Hide</span><span className="btn">Pause</span></div>
  </div>
);
