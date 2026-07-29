export default function Home() {
  return (
    <main style={{
      minHeight:"100vh",
      background:"#090B12",
      color:"white",
      padding:"60px",
      fontFamily:"Inter,sans-serif"
    }}>
      <h1 style={{fontSize:"4rem",marginBottom:0}}>
        Macksie
      </h1>

      <h2 style={{color:"#66ff99"}}>
        Communication, reinvented.
      </h2>

      <p style={{maxWidth:700,fontSize:"1.25rem",lineHeight:1.7}}>
        The communications operating system.
        AI, messaging, voice, automation, websites,
        knowledge, and cloud services working together
        as one intelligent platform.
      </p>

      <div style={{
        display:"flex",
        gap:"16px",
        marginTop:"40px",
        flexWrap:"wrap"
      }}>
        <button>Launch Dashboard</button>
        <button>Open AI</button>
        <button>Communications</button>
        <button>Developer Portal</button>
      </div>
    </main>
  );
}
