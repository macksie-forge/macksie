import {
  AppBar, Box, Button, Container, Stack, Toolbar, Typography
} from "@mui/material";
import "./App.css";
import LiveDemo from "./components/LiveDemo";
import CharterPage from "./pages/CharterPage";
import GitPage from "./pages/GitPage";

const features = [
  ["COM", "Talk without limits", "Messages, voice, video, email and groups in one private communications system."],
  ["AI", "Intelligence you control", "Connect local and cloud AI models without surrendering your identity or data."],
  ["WEB", "Your place online", "Own your profile, website, files and services at your own Macksie address."],
  ["SYNC", "A network that survives", "Trusted devices keep working offline and synchronize when they reconnect."]
];

export default function App() {
  if (window.location.pathname === "/git" || window.location.pathname === "/git/") {
    return <GitPage />;
  }

  if (window.location.pathname === "/charter" || window.location.pathname === "/charter/") {
    return <CharterPage />;
  }

  return (
    <Box className="page">
      <AppBar position="fixed" elevation={0} className="nav">
        <Container maxWidth="xl">
          <Toolbar disableGutters>
            <Typography className="logo">MACKSIE</Typography>
            <Stack direction="row" spacing={3} className="links">
              <a href="#platform">Platform</a>
              <a href="#ownership">Ownership</a>
              <a href="/charter">Charter</a>
              <a href="#future">Future</a>
            </Stack>
            <Button className="navButton">Enter Macksie</Button>
          </Toolbar>
        </Container>
      </AppBar>

      <Container maxWidth="xl" className="hero">
        <Box className="heroText">
          <Typography className="eyebrow">
            THE COMMUNICATIONS OPERATING SYSTEM
          </Typography>

          <Typography component="h1">
            Communication,
            <br />
            <span>reinvented.</span>
          </Typography>

          <Typography className="intro">
            Every conversation. Every AI. Every website. Every automation.
            One interface that belongs to you.
          </Typography>

          <Stack direction={{ xs: "column", sm: "row" }} spacing={2}>
            <Button className="primary">Launch Macksie</Button>
            <Button className="secondary" href="#platform">
              Explore the platform
            </Button>
          </Stack>

          <Typography className="ownershipLine">
            YOUR IDENTITY · YOUR DATA · YOUR SERVER · YOUR RULES
          </Typography>
        </Box>

        <Box className="visual">
          <Box className="ring ring1" />
          <Box className="ring ring2" />

          <Box className="core">
            <Typography>M</Typography>
            <strong>MACKSIE</strong>
            <small>ONE INTERFACE</small>
          </Box>

          <Box className="node n1"><strong>COM</strong><span>Talk</span></Box>
          <Box className="node n2"><strong>AI</strong><span>Think</span></Box>
          <Box className="node n3"><strong>WEB</strong><span>Publish</span></Box>
          <Box className="node n4"><strong>SYNC</strong><span>Own</span></Box>
        </Box>
      </Container>

      <Container maxWidth="xl" id="platform" className="section">
        <Typography className="eyebrow">ONE CONNECTED PLATFORM</Typography>
        <Typography component="h2">
          Your whole digital life should not belong to disconnected companies.
        </Typography>

        <Box className="grid">
          {features.map(([code, title, text], index) => (
            <Box className="card" key={code}>
              <span className="number">0{index + 1}</span>
              <strong className="code">{code}</strong>
              <Typography component="h3">{title}</Typography>
              <Typography>{text}</Typography>
            </Box>
          ))}
        </Box>
      </Container>

      <Container maxWidth="xl" id="ownership" className="section">
        <Box className="statement">
          <Box>
            <Typography className="eyebrow">
              THE INTERNET SHOULD BELONG TO PEOPLE
            </Typography>
            <Typography component="h2">
              Your home online is more than an account.
            </Typography>
          </Box>

          <Box>
            <Typography>
              A Macksie is your identity, your node and your space. Host it
              yourself, connect the devices you trust and decide what leaves
              your network.
            </Typography>
            <Box className="domain">
              <small>YOUR ADDRESS</small>
              <strong>maxwell.macksie.com</strong>
            </Box>
          </Box>
        </Box>
      </Container>

      <Container maxWidth="xl" className="section demo-section">
        <Typography className="eyebrow">SEE THE SYSTEM COME ALIVE</Typography>
        <Typography component="h2" className="demo-section-title">
          One interface. Four connected worlds.
        </Typography>
        <LiveDemo />
      </Container>

      <Container maxWidth="xl" id="future" className="final">
        <Typography className="eyebrow">THIS IS ONLY THE BEGINNING</Typography>
        <Typography component="h2">
          We are going to change the way the world talks.
        </Typography>
        <Button className="primary">Build the future</Button>
      </Container>
    </Box>
  );
}
