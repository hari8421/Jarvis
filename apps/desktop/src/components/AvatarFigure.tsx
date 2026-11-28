import avatar from "../assets/jarvis-cinematic.jpg";

interface Props {
  walking?: boolean;
  speaking?: boolean;
}

/**
 * A lightweight articulated JARVIS figure. The portrait supplies the helmet;
 * the rest of the body is layered CSS so idle breathing, head turns, and the
 * walking gait feel more human without shipping a heavy 3D model.
 */
export function AvatarFigure({ walking = false, speaking = false }: Props) {
  const state = [walking ? "is-walking" : "is-idle", speaking ? "is-speaking" : ""]
    .filter(Boolean)
    .join(" ");
  return (
    <div className={`avatar-figure ${state}`} aria-hidden="true">
      <span className="figure-aura" />
      <span className="figure-shadow" />
      <span className="figure-leg figure-leg-left" />
      <span className="figure-leg figure-leg-right" />
      <span className="figure-arm figure-arm-left" />
      <span className="figure-arm figure-arm-right" />
      <span className="figure-torso">
        <span className="figure-core" />
      </span>
      <span className="figure-neck" />
      <span className="figure-head">
        <img src={avatar} alt="" />
        <span className="figure-eyes" />
      </span>
      {speaking && (
        <span className="figure-voice">
          <i />
          <i />
          <i />
        </span>
      )}
    </div>
  );
}
