// ═══════════════════════════════════════════════════════════════════════
//  bazus · interface / parts / Message
//  Empty and broken screens still owe people a next step.
//
//  Rayyan
// ═══════════════════════════════════════════════════════════════════════

interface Props {
  title: string;
  text: string;
  retry?: () => void;
}

export function Message({ title, text, retry }: Props) {
  return (
    <div className="message" role={retry ? "alert" : undefined}>
      <h1>{title}</h1>
      <p>{text}</p>
      {retry && (
        <button type="button" className="button" onClick={retry}>
          Try again
        </button>
      )}
    </div>
  );
}
