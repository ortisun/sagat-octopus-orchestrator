export default async function validar(input: { pedido?: string, valorCentavos?: number, moeda?: string }) {
  const pedido = input.pedido?.trim() ?? "";
  const valor = input.valorCentavos ?? 0;
  if (!pedido || !Number.isSafeInteger(valor) || valor <= 0 || input.moeda !== "BRL") {
    return { valido: false, motivo: "PEDIDO_INVALIDO" };
  }
  return { valido: true, pedido, valorCentavos: valor, moeda: "BRL" };
}
