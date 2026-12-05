

document.querySelectorAll('.btn-copy').forEach(btn => {
    btn.addEventListener('click', () => {
        const code = document.getElementById('code-' + btn.dataset.copy).innerText;
        navigator.clipboard.writeText(code).then(() => {
            const old = btn.textContent;
            btn.textContent = 'Copiado ✓';
            setTimeout(() => btn.textContent = old, 1500);
        });
    });
});


/*shared*/
function sharesbutton() {
    navigator.share({
        title: document.title,
        text: "COMPARTILHAR " + document.title + " \n",
        url: window.location.href
    });
}

var creditsyear = new Date();
document.getElementById("datacedencer").innerHTML = creditsyear.getFullYear();